// Edit mode. Everything here is created when the mode starts and destroyed when it ends.

import { HOME } from "../selectors";
import { button, el, shadowHost, toast, UI_CSS } from "./dom";
import { CUSTOM, fullOrder, isVisible, moveKey, setVisible, type HomeLayout } from "./model";
import { newRowId } from "./pin";

export interface Ctx {
  layout(): HomeLayout;
  update(mutate: (l: HomeLayout) => void): Promise<boolean>;
  /** Section elements in display order. */
  sections(): HTMLElement[];
  /** Tags currently on the page, in display order. */
  tags(): { key: string; title: string }[];
  exit(): void;
}

const TOOLS_CSS = `${UI_CSS}
:host { display: block; }
div { display: flex; gap: 6px; align-items: center; margin: 0 0 8px; padding: 6px; border: 1px dashed #f44336; border-radius: 8px; background: rgba(33,33,33,.95); width: fit-content; }
.handle { cursor: grab; touch-action: none; }
span { font-size: 12px; color: #aaa; margin-right: 6px; }
`;

const BAR_CSS = `${UI_CSS}
.bar { position: fixed; left: 50%; bottom: 88px; transform: translateX(-50%); z-index: 2500; display: flex; gap: 8px; align-items: center; background: #212121; border: 1px solid #444; border-radius: 10px; padding: 8px 12px; box-shadow: 0 6px 24px rgba(0,0,0,.6); white-space: nowrap; font-size: 14px; }
.tags { position: fixed; left: 50%; bottom: 140px; transform: translateX(-50%); z-index: 2500; display: flex; flex-wrap: wrap; gap: 6px; width: max-content; max-width: 80vw; max-height: 40vh; overflow: auto; background: #212121; border: 1px solid #444; border-radius: 10px; padding: 10px; }
.tag { display: flex; gap: 2px; align-items: center; background: #2c2c2c; border-radius: 8px; padding: 3px 4px 3px 10px; font-size: 13px; }
.tag.off span { opacity: .4; text-decoration: line-through; }
.tag button { min-width: 24px; height: 24px; padding: 0 4px; }
`;

const keysOf = (ctx: Ctx) => ctx.sections().map((s) => s.dataset.ytmrKey!);

function move(ctx: Ctx, key: string, target: string, after: boolean) {
  const present = keysOf(ctx);
  void ctx.update((l) => {
    l.sectionOrder = moveKey(fullOrder(l.sectionOrder, present), key, target, after);
  });
}

function step(ctx: Ctx, key: string, delta: -1 | 1) {
  const keys = keysOf(ctx);
  const target = keys[keys.indexOf(key) + delta];
  if (target) move(ctx, key, target, delta > 0);
}

/** Pointer-events drag: shows a drop indicator, applies on release, Escape cancels. */
function startDrag(ctx: Ctx, handle: HTMLElement, key: string, down: PointerEvent) {
  down.preventDefault();
  handle.setPointerCapture(down.pointerId);
  let target: { el: HTMLElement; after: boolean } | null = null;
  const clear = () => {
    target?.el.removeAttribute("data-ytmr-drop");
    target = null;
  };
  const onMove = (e: PointerEvent) => {
    if (e.clientY < 120) window.scrollBy(0, -16);
    else if (e.clientY > innerHeight - 160) window.scrollBy(0, 16);
    clear();
    for (const s of ctx.sections()) {
      const r = s.getBoundingClientRect();
      if (e.clientY >= r.top && e.clientY <= r.bottom && s.dataset.ytmrKey !== key) {
        target = { el: s, after: e.clientY > r.top + r.height / 2 };
        s.setAttribute("data-ytmr-drop", target.after ? "after" : "before");
        break;
      }
    }
  };
  const finish = (apply: boolean) => {
    handle.removeEventListener("pointermove", onMove);
    removeEventListener("keydown", onKey, true);
    if (apply && target) move(ctx, key, target.el.dataset.ytmrKey!, target.after);
    clear();
  };
  const onKey = (e: KeyboardEvent) => {
    if (e.key === "Escape") {
      e.stopImmediatePropagation();
      finish(false);
    }
  };
  handle.addEventListener("pointermove", onMove);
  handle.addEventListener("pointerup", () => finish(true), { once: true });
  handle.addEventListener("pointercancel", () => finish(false), { once: true });
  addEventListener("keydown", onKey, true);
}

function toolbar(ctx: Ctx, section: HTMLElement, key: string): HTMLElement {
  const [host, root] = shadowHost("ytmr-tools", TOOLS_CSS);
  const box = el("div");
  const visible = isVisible(ctx.layout(), key);
  const custom = key.startsWith(CUSTOM);
  const original = custom
    ? (ctx.layout().customRows.find((r) => CUSTOM + r.id === key)?.name ?? "")
    : (section.querySelector(HOME.sectionTitle)?.textContent?.trim() ?? "");

  const handle = button("⠿", "Glisser pour déplacer", () => {}, "handle");
  handle.addEventListener("pointerdown", (e) => startDrag(ctx, handle, key, e));

  const controls: HTMLElement[] = [];
  const rename = () => {
    const input = el("input");
    input.value = ctx.layout().labels[key] ?? original;
    input.maxLength = 80;
    const save = () => {
      const value = input.value.trim();
      box.replaceChildren(...controls);
      void ctx.update((l) => {
        if (value && value !== original) l.labels[key] = value;
        else delete l.labels[key];
      });
    };
    input.addEventListener("keydown", (e) => {
      e.stopPropagation();
      if (e.key === "Enter") save();
      if (e.key === "Escape") box.replaceChildren(...controls);
    });
    box.replaceChildren(input, button("OK", "Valider", save, "primary"));
    input.focus();
  };

  if (!visible) controls.push(el("span", { text: "masquée" }));
  // A section without a visible title (artist suggestions) has nothing to rename.
  const renamable = custom || !!original;
  controls.push(
    handle,
    button(visible ? "👁" : "🚫", visible ? "Masquer" : "Afficher", () => {
      void ctx.update((l) => setVisible(l, key, !visible));
    }),
    ...(renamable ? [button("✎", "Renommer", rename)] : []),
    button("↑", "Monter", () => step(ctx, key, -1)),
    button("↓", "Descendre", () => step(ctx, key, 1)),
  );
  if (custom) {
    controls.push(
      button("🗑", "Supprimer la rangée", () => {
        void ctx.update((l) => {
          l.customRows = l.customRows.filter((r) => CUSTOM + r.id !== key);
          l.sectionOrder = l.sectionOrder.filter((k) => k !== key);
          l.hiddenSections = l.hiddenSections.filter((k) => k !== key);
          delete l.labels[key];
        });
      }),
    );
  }
  box.append(...controls);
  root.append(box);
  return host;
}

/** Keeps one up-to-date toolbar per section. Safe to call after every change. */
export function syncToolbars(ctx: Ctx) {
  for (const section of ctx.sections()) {
    const key = section.dataset.ytmrKey!;
    const signature = JSON.stringify([key, isVisible(ctx.layout(), key), ctx.layout().labels[key] ?? ""]);
    // Our own rows use a shadow root: the toolbar goes inside it.
    const parent: ParentNode = section.shadowRoot ?? section;
    const old = [...parent.children].find((c) => c.classList.contains("ytmr-tools")) as HTMLElement | undefined;
    if (old?.dataset.ytmrSig === signature) continue;
    const node = toolbar(ctx, section, key);
    node.dataset.ytmrSig = signature;
    old?.remove();
    parent.prepend(node);
  }
}

let bar: HTMLElement | null = null;
let barSignature = "";
let tagsOpen = false;

export function syncBar(ctx: Ctx) {
  if (!bar) {
    const [host, root] = shadowHost("ytmr-bar", BAR_CSS);
    root.append(el("div", { class: "root" }));
    document.documentElement.append(host);
    bar = host;
    barSignature = "";
  }
  const layout = ctx.layout();
  const tags = tagsOpen ? ctx.tags() : [];
  // Rebuild only on change: a click must not be lost because the page mutated.
  const signature = JSON.stringify([tagsOpen, tags, layout.tags]);
  if (signature === barSignature) return;
  barSignature = signature;
  const box = bar.shadowRoot!.querySelector(".root")!;
  const focused = (bar.shadowRoot!.activeElement as HTMLElement | null)?.title;

  const addRow = () => {
    void ctx
      .update((l) => {
        l.customRows.push({ id: newRowId(), name: `Ma section ${l.customRows.length + 1}`, items: [] });
      })
      .then((ok) => ok && toast("Section ajoutée à l'accueil"));
  };
  const parts: Node[] = [
    el(
      "div",
      { class: "bar" },
      el("span", { text: "Personnalisation de l'accueil" }),
      button("Tags…", "Régler les tags", () => {
        tagsOpen = !tagsOpen;
        syncBar(ctx);
      }),
      button("+ Ajouter une section", "Ajouter une section", addRow),
      button("Terminé", "Quitter le mode édition", () => ctx.exit(), "primary"),
    ),
  ];

  if (tagsOpen) {
    const keys = tags.map((t) => t.key);
    const shift = (key: string, delta: -1 | 1) => {
      const target = keys[keys.indexOf(key) + delta];
      if (!target) return;
      void ctx.update((l) => {
        l.tags.order = moveKey(fullOrder(l.tags.order, keys), key, target, delta > 0);
      });
    };
    parts.push(
      el(
        "div",
        { class: "tags" },
        button(layout.tags.hideBar ? "Afficher la barre" : "Masquer la barre", "Barre de tags", () => {
          void ctx.update((l) => {
            l.tags.hideBar = !l.tags.hideBar;
          });
        }),
        ...tags.map((t) => {
          const off = layout.tags.hidden.includes(t.key);
          return el(
            "div",
            { class: off ? "tag off" : "tag" },
            el("span", { text: t.title }),
            button("←", `Avancer ${t.title}`, () => shift(t.key, -1)),
            button("→", `Reculer ${t.title}`, () => shift(t.key, 1)),
            button(off ? "🚫" : "👁", `${off ? "Afficher" : "Masquer"} ${t.title}`, () => {
              void ctx.update((l) => {
                l.tags.hidden = l.tags.hidden.filter((k) => k !== t.key);
                if (!off) l.tags.hidden.push(t.key);
              });
            }),
          );
        }),
      ),
    );
  }
  box.replaceChildren(...parts);
  if (focused) box.querySelector<HTMLElement>(`[title="${CSS.escape(focused)}"]`)?.focus();
}

export function destroyEditUi(contents: Element | null) {
  bar?.remove();
  bar = null;
  tagsOpen = false;
  for (const section of contents?.children ?? []) {
    (section.shadowRoot ?? section).querySelector(".ytmr-tools")?.remove();
    section.removeAttribute("data-ytmr-drop");
  }
}
