// Edit mode. Everything here is created when the mode starts and destroyed when it ends.

import { HOME } from "../selectors";
import { button, el, iconButton, shadowHost, toast, UI_CSS } from "./dom";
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
:host { display: block; position: absolute; top: 10px; right: 12px; z-index: 20; opacity: 0; transition: opacity .15s; cursor: default; }
div { display: flex; gap: 6px; align-items: center; padding: 6px; border-radius: 24px; background: rgba(33,33,33,.96); box-shadow: 0 4px 16px rgba(0,0,0,.5); }
span { font-size: 13px; color: #aaa; padding: 0 8px; white-space: nowrap; }
`;

const TAG_CSS = `${UI_CSS}
:host { position: absolute; top: 6px; left: 50%; transform: translateX(-50%); z-index: 5; opacity: 0; pointer-events: auto; }
button.icon { width: 28px; min-width: 28px; height: 28px; background: #212121; }
button.icon:hover { background: #444; }
`;

const BAR_CSS = `${UI_CSS}
.bar { position: fixed; left: 50%; bottom: 88px; transform: translateX(-50%); z-index: 2500; display: flex; gap: 8px; align-items: center; background: #212121; border: 1px solid rgba(255,255,255,.12); border-radius: 30px; padding: 8px 8px 8px 20px; box-shadow: 0 8px 28px rgba(0,0,0,.6); white-space: nowrap; font-size: 14px; }
.bar span { color: #aaa; margin-right: 8px; }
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

function moveTag(ctx: Ctx, key: string, target: string, after: boolean) {
  const keys = ctx.tags().map((t) => t.key);
  void ctx.update((l) => {
    l.tags.order = moveKey(fullOrder(l.tags.order, keys), key, target, after);
  });
}

const chips = () => [...document.querySelectorAll<HTMLElement>(`${HOME.chipRow} > ${HOME.chip}[data-ytmr-key]`)];

/** The section or tag under an event, unless it hit one of our own controls. */
function component(ctx: Ctx, e: Event): { node: HTMLElement; tag: boolean } | null {
  const path = e.composedPath();
  if (path.some((n) => n instanceof HTMLButtonElement || n instanceof HTMLInputElement)) return null;
  const sections = ctx.sections();
  const tags = chips();
  for (const n of path) {
    if (!(n instanceof HTMLElement)) continue;
    if (sections.includes(n)) return { node: n, tag: false };
    if (tags.includes(n)) return { node: n, tag: true };
  }
  return null;
}

/** Pointer-events drag: shows a drop indicator, applies on release, Escape cancels. */
function startDrag(ctx: Ctx, node: HTMLElement, tag: boolean, down: PointerEvent) {
  const key = node.dataset.ytmrKey!;
  let dragged = false;
  let target: { el: HTMLElement; after: boolean } | null = null;
  const clear = () => {
    target?.el.removeAttribute("data-ytmr-drop");
    target = null;
  };
  const onMove = (e: PointerEvent) => {
    if (!dragged) {
      if (Math.hypot(e.clientX - down.clientX, e.clientY - down.clientY) < 6) return;
      dragged = true;
      node.setAttribute("data-ytmr-dragging", "");
    }
    if (!tag && e.clientY < 120) window.scrollBy(0, -16);
    else if (!tag && e.clientY > innerHeight - 160) window.scrollBy(0, 16);
    clear();
    for (const other of tag ? chips() : ctx.sections()) {
      const r = other.getBoundingClientRect();
      const inside = e.clientY >= r.top && e.clientY <= r.bottom && (!tag || (e.clientX >= r.left && e.clientX <= r.right));
      if (!inside || other === node) continue;
      target = { el: other, after: tag ? e.clientX > r.left + r.width / 2 : e.clientY > r.top + r.height / 2 };
      other.setAttribute("data-ytmr-drop", target.after ? "after" : "before");
      break;
    }
  };
  const finish = (apply: boolean) => {
    node.removeEventListener("pointermove", onMove);
    node.removeEventListener("pointerup", onUp);
    node.removeEventListener("pointercancel", onCancel);
    removeEventListener("keydown", onKey, true);
    node.removeAttribute("data-ytmr-dragging");
    if (apply && target) (tag ? moveTag : move)(ctx, key, target.el.dataset.ytmrKey!, target.after);
    clear();
  };
  const onUp = () => finish(true);
  const onCancel = () => finish(false);
  const onKey = (e: KeyboardEvent) => {
    if (e.key === "Escape") {
      e.stopImmediatePropagation();
      finish(false);
    }
  };
  node.setPointerCapture(down.pointerId);
  node.addEventListener("pointermove", onMove);
  node.addEventListener("pointerup", onUp);
  node.addEventListener("pointercancel", onCancel);
  addEventListener("keydown", onKey, true);
}

/** Page-wide listeners of the edit mode; returns their removal. */
function listen(ctx: Ctx): () => void {
  const abort = new AbortController();
  const options = { capture: true, signal: abort.signal };
  addEventListener(
    "pointerdown",
    (e) => {
      const hit = e.button === 0 ? component(ctx, e) : null;
      if (!hit) return;
      e.preventDefault();
      startDrag(ctx, hit.node, hit.tag, e);
    },
    options,
  );
  // Editing never plays, filters or navigates.
  addEventListener(
    "click",
    (e) => {
      if (!component(ctx, e)) return;
      e.preventDefault();
      e.stopImmediatePropagation();
    },
    options,
  );
  // Keyboard alternative to dragging: arrows on the focused component.
  addEventListener(
    "keydown",
    (e) => {
      const node = document.activeElement as HTMLElement | null;
      if (!node?.dataset.ytmrKey) return;
      const delta = e.key === "ArrowUp" || e.key === "ArrowLeft" ? -1 : e.key === "ArrowDown" || e.key === "ArrowRight" ? 1 : 0;
      const tag = chips().includes(node);
      if (!delta || (!tag && !ctx.sections().includes(node))) return;
      e.preventDefault();
      e.stopImmediatePropagation();
      if (!tag) return step(ctx, node.dataset.ytmrKey, delta);
      const keys = ctx.tags().map((t) => t.key);
      const target = keys[keys.indexOf(node.dataset.ytmrKey) + delta];
      if (target) moveTag(ctx, node.dataset.ytmrKey, target, delta > 0);
    },
    options,
  );
  return () => abort.abort();
}

function toolbar(ctx: Ctx, section: HTMLElement, key: string): HTMLElement {
  const [host, root] = shadowHost("ytmr-tools", TOOLS_CSS);
  const box = el("div");
  const visible = isVisible(ctx.layout(), key);
  const custom = key.startsWith(CUSTOM);
  const original = custom
    ? (ctx.layout().customRows.find((r) => CUSTOM + r.id === key)?.name ?? "")
    : (section.querySelector(HOME.sectionTitle)?.textContent?.trim() ?? "");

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

  controls.push(el("span", { text: visible ? "Glisser pour déplacer" : "Masquée" }));
  // A section without a visible title (artist suggestions) has nothing to rename.
  const renamable = custom || !!original;
  controls.push(
    iconButton(visible ? "eye" : "eyeOff", visible ? "Masquer" : "Afficher", () => {
      void ctx.update((l) => setVisible(l, key, !visible));
    }),
    ...(renamable ? [iconButton("edit", "Renommer", rename)] : []),
  );
  if (custom) {
    controls.push(
      iconButton("trash", "Supprimer la rangée", () => {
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

/** Replaces our control inside `parent` only when its signature changed. */
function sync(parent: ParentNode, className: string, signature: string, build: () => HTMLElement) {
  const old = [...parent.children].find((c) => c.classList.contains(className)) as HTMLElement | undefined;
  if (old?.dataset.ytmrSig === signature) return;
  const node = build();
  node.dataset.ytmrSig = signature;
  old?.remove();
  parent.append(node);
}

function tagTools(ctx: Ctx, key: string, title: string, off: boolean): HTMLElement {
  const [host, root] = shadowHost("ytmr-tag-tools", TAG_CSS);
  const label = `${off ? "Afficher" : "Masquer"} ${title}`;
  root.append(
    iconButton(off ? "eyeOff" : "eye", label, () => {
      void ctx.update((l) => {
        l.tags.hidden = l.tags.hidden.filter((k) => k !== key);
        if (!off) l.tags.hidden.push(key);
      });
    }),
  );
  return host;
}

/** Keeps one up-to-date control per section and tag. Safe to call after every change. */
export function syncToolbars(ctx: Ctx) {
  for (const section of ctx.sections()) {
    const key = section.dataset.ytmrKey!;
    const visible = isVisible(ctx.layout(), key);
    section.toggleAttribute("data-ytmr-off", !visible);
    section.toggleAttribute("data-ytmr-editing", true);
    section.tabIndex = 0;
    // Our own rows use a shadow root: the toolbar goes inside it.
    sync(section.shadowRoot ?? section, "ytmr-tools", JSON.stringify([key, visible, ctx.layout().labels[key] ?? ""]), () =>
      toolbar(ctx, section, key),
    );
  }
  for (const chip of chips()) {
    const key = chip.dataset.ytmrKey!;
    const off = ctx.layout().tags.hidden.includes(key);
    chip.toggleAttribute("data-ytmr-off", off);
    chip.tabIndex = 0;
    const title = chip.querySelector(HOME.chipText)?.textContent?.trim() ?? key;
    sync(chip, "ytmr-tag-tools", JSON.stringify([key, off]), () => tagTools(ctx, key, title, off));
  }
}

let bar: HTMLElement | null = null;
let barSignature = "";
let unlisten: (() => void) | null = null;

export function syncBar(ctx: Ctx) {
  if (!bar) {
    const [host, root] = shadowHost("ytmr-bar", BAR_CSS);
    root.append(el("div", { class: "root" }));
    document.documentElement.append(host);
    bar = host;
    barSignature = "";
    unlisten = listen(ctx);
  }
  const hideBar = ctx.layout().tags.hideBar;
  // Rebuild only on change: a click must not be lost because the page mutated.
  if (String(hideBar) === barSignature) return;
  barSignature = String(hideBar);
  const box = bar.shadowRoot!.querySelector(".root")!;
  const focused = (bar.shadowRoot!.activeElement as HTMLElement | null)?.title;

  const addRow = () => {
    void ctx
      .update((l) => {
        l.customRows.push({ id: newRowId(), name: `Ma section ${l.customRows.length + 1}`, items: [] });
      })
      .then((ok) => ok && toast("Section ajoutée à l'accueil"));
  };
  box.replaceChildren(
    el(
      "div",
      { class: "bar" },
      el("span", { text: "Glissez les blocs et les tags pour les déplacer" }),
      button(hideBar ? "Afficher les tags" : "Masquer les tags", "Barre de tags", () => {
        void ctx.update((l) => {
          l.tags.hideBar = !l.tags.hideBar;
        });
      }),
      button("+ Section", "Ajouter une section", addRow),
      button("Terminé", "Quitter le mode édition", () => ctx.exit(), "primary"),
    ),
  );
  if (focused) box.querySelector<HTMLElement>(`[title="${CSS.escape(focused)}"]`)?.focus();
}

export function destroyEditUi(contents: Element | null) {
  unlisten?.();
  unlisten = null;
  bar?.remove();
  bar = null;
  for (const node of [...(contents?.children ?? []), ...chips()] as HTMLElement[]) {
    for (const root of [node, node.shadowRoot])
      root?.querySelectorAll(":scope > .ytmr-tools, :scope > .ytmr-tag-tools").forEach((n) => n.remove());
    for (const name of ["data-ytmr-drop", "data-ytmr-off", "data-ytmr-editing", "data-ytmr-dragging"]) node.removeAttribute(name);
    if (node.dataset.ytmrKey) node.removeAttribute("tabindex");
  }
}
