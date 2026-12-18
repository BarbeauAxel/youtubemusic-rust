// "Accueil" tab: the same HomeLayout as the in-page edit mode. Rust stores and validates it;
// this file only sends changes and re-renders from `home_view`. Titles come from YouTube or
// the user, so they are only ever set with textContent / value.

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { emojiPicker } from "./inject/home/emoji";
import { icon, type Icon } from "./inject/home/icons";
import { addRow, CUSTOM, fullOrder, moveKey, setVisible, type CustomRow, type HomeLayout } from "./inject/home/model";
import { drag } from "./inject/home/sortable";

interface Entry {
  key: string;
  title: string;
  visible: boolean;
  custom: boolean;
}
interface HomeView {
  layout: HomeLayout;
  sections: Entry[];
  tags: Entry[];
}

const PRESETS = { default: "YouTube par défaut", minimal: "Minimal", complete: "Complet", custom: "Personnalisé" };
const MAX_FILE = 256 * 1024;

const $ = <T extends HTMLElement>(s: string) => document.querySelector<T>(s)!;

let view: HomeView;
let dragging = false;
let stale = false;

function el<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  props: Partial<HTMLElementTagNameMap[K]> = {},
  children: (Node | string)[] = [],
): HTMLElementTagNameMap[K] {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children);
  return node;
}

function iconButton(id: string, name: Icon, title: string, onclick: () => void) {
  const b = el("button", { type: "button", className: "act", title, onclick }, []);
  b.append(icon(name));
  b.dataset.focus = id;
  b.setAttribute("aria-label", title);
  return b;
}

function status(text: string, error = false) {
  const s = $("#home-status");
  s.textContent = text;
  s.classList.toggle("error", error);
}

/** Runs a command, reports a refusal in the tab, then re-renders from the stored state. */
async function run<T>(work: () => Promise<T>): Promise<T | undefined> {
  status("");
  try {
    return await work();
  } catch (e) {
    status(String(e), true);
    return undefined;
  } finally {
    await refresh();
  }
}

function update(mutate: (l: HomeLayout) => void) {
  const layout = structuredClone(view.layout);
  mutate(layout);
  return run(() => invoke("home_layout_set", { layout }));
}

async function refresh() {
  // Re-rendering under the pointer or the caret would cancel what the user is doing.
  const active = document.activeElement;
  const typing = active instanceof HTMLInputElement && active.type !== "checkbox" && !!active.closest("#tab-home");
  if (dragging || (typing && active.value !== active.defaultValue)) {
    stale = true;
    return;
  }
  stale = false;
  view = await invoke<HomeView>("home_view");
  render();
}

// ---------------------------------------------------------------- ordered lists

type Reorder = (keys: string[]) => unknown;

/** The whole row is the drag handle (Pointer Events); ↑ ↓ on the focused row does the same. */
function draggable(row: HTMLElement, list: string, keys: string[], key: string, save: Reorder) {
  row.dataset.list = list;
  row.dataset.key = key;
  row.dataset.focus = `${list}:${key}`;
  row.classList.add("movable");
  row.tabIndex = 0;
  row.title = "Glisser pour déplacer";
  row.onkeydown = (e) => {
    const dir = e.key === "ArrowUp" ? -1 : e.key === "ArrowDown" ? 1 : 0;
    const target = keys[keys.indexOf(key) + dir];
    if (e.target !== row || !dir) return;
    e.preventDefault();
    if (target !== undefined) save(moveKey(keys, key, target, dir > 0));
  };
  row.onpointerdown = (down) => {
    if (down.button !== 0 || (down.target as Element).closest("button, input")) return;
    down.preventDefault();
    row.focus();
    row.setPointerCapture(down.pointerId);
    dragging = true;
    drag({
      down,
      node: row,
      items: [...document.querySelectorAll<HTMLElement>(`[data-list="${list}"]`)],
      axis: "y",
      scroller: row.closest("main"),
      drop: (other, after) => save(moveKey(keys, key, other.dataset.key!, after)),
      end: () => {
        dragging = false;
        if (stale) void refresh();
      },
    });
  };
  return row;
}

/** Saves on Enter or blur; `defaultValue` tells a pending edit apart from an untouched field. */
function field(id: string, value: string, placeholder: string, maxLength: number, save: (v: string) => void) {
  const input = el("input", { type: "text", defaultValue: value, placeholder, maxLength });
  input.dataset.focus = id;
  input.setAttribute("aria-label", placeholder);
  input.onchange = () => {
    input.defaultValue = input.value;
    save(input.value.trim());
  };
  input.onblur = () => {
    if (stale) void refresh();
  };
  return input;
}

function item(children: Node[], off = false) {
  return el("div", { className: off ? "item off" : "item" }, children);
}

// ---------------------------------------------------------------- rendering

function renderSections() {
  const keys = view.sections.map((s) => s.key);
  const save: Reorder = (order) => update((l) => (l.sectionOrder = fullOrder(order, l.sectionOrder)));
  const rows = view.sections.map((s) => {
    const rename = field(`label:${s.key}`, view.layout.labels[s.key] ?? "", "Renommer", 80, (v) =>
      void update((l) => {
        if (v && v !== s.title) l.labels[s.key] = v;
        else delete l.labels[s.key];
      }),
    );
    rename.classList.add("rename");
    const eye = iconButton(`show:${s.key}`, s.visible ? "eye" : "eyeOff", `${s.visible ? "Masquer" : "Afficher"} ${s.title}`, () =>
      void update((l) => setVisible(l, s.key, !s.visible)),
    );
    const emoji = view.layout.emojis[s.key] ?? "";
    const title = s.custom ? `${s.title} (ma rangée)` : s.title;
    const name = el("span", { className: "name", textContent: emoji ? `${emoji} ${title}` : title });
    const smile = iconButton(`emoji:${s.key}`, "smile", `Emoji de ${s.title}`, () => {
      const open = row.nextElementSibling;
      if (open?.classList.contains("emojis")) return open.remove();
      const picker = emojiPicker(
        emoji,
        (chosen) => {
          picker.remove();
          void update((l) => {
            if (chosen) l.emojis[s.key] = chosen;
            else delete l.emojis[s.key];
          });
        },
        () => picker.remove(),
      );
      row.after(picker);
    });
    const row = draggable(item([name, rename, smile, eye], !s.visible), "sections", keys, s.key, save);
    return row;
  });
  $("#home-sections").replaceChildren(
    ...(rows.length ? rows : [el("p", { className: "hint", textContent: "Aucune section connue pour l’instant : ouvrez l’accueil une fois." })]),
  );
}

function renderTags() {
  const keys = view.tags.map((t) => t.key);
  const save: Reorder = (order) => update((l) => (l.tags.order = fullOrder(order, l.tags.order)));
  const rows = view.tags.map((t) => {
    const eye = iconButton(`tag:${t.key}`, t.visible ? "eye" : "eyeOff", `${t.visible ? "Masquer" : "Afficher"} le tag ${t.title}`, () =>
      void update((l) => {
        l.tags.hidden = l.tags.hidden.filter((k) => k !== t.key);
        if (t.visible) l.tags.hidden.push(t.key);
      }),
    );
    const name = el("span", { className: "name", textContent: t.title });
    return draggable(item([name, eye], !t.visible), "tags", keys, t.key, save);
  });
  $("#home-tags").replaceChildren(...rows);
}

function pageKind(url: URL): string {
  if (url.pathname === "/playlist") return "Playlist";
  if (url.pathname.startsWith("/browse/MPRE")) return "Album";
  if (url.pathname.startsWith("/channel/") || url.pathname.startsWith("/@")) return "Artiste";
  return "Page";
}

function addForm(row: CustomRow) {
  const url = el("input", { type: "text", placeholder: "https://music.youtube.com/playlist?list=…", maxLength: 2000 });
  const title = el("input", { type: "text", placeholder: "Titre (facultatif)", maxLength: 200 });
  url.dataset.focus = `add-url:${row.id}`;
  title.dataset.focus = `add-title:${row.id}`;
  const add = el("button", { type: "submit", className: "btn small", textContent: "Ajouter" });
  const form = el("form", { className: "add" }, [url, title, add]);
  form.onsubmit = (e) => {
    e.preventDefault();
    let parsed: URL;
    try {
      parsed = new URL(url.value.trim());
    } catch {
      return status("Collez une adresse commençant par https://music.youtube.com/", true);
    }
    const item = { url: parsed.href, title: title.value.trim() || pageKind(parsed), cover: "" };
    // Emptied first so that the re-render is not held back by a pending edit.
    url.value = title.value = "";
    void update((l) => l.customRows.find((r) => r.id === row.id)?.items.push(item));
  };
  return form;
}

function rowCard(row: CustomRow) {
  const key = CUSTOM + row.id;
  const edit = (mutate: (r: CustomRow) => void) =>
    update((l) => {
      const r = l.customRows.find((x) => x.id === row.id);
      if (r) mutate(r);
    });
  const remove = iconButton(`del:${row.id}`, "trash", "Supprimer la rangée", () =>
    void update((l) => {
      l.customRows = l.customRows.filter((r) => r.id !== row.id);
      for (const list of ["sectionOrder", "hiddenSections", "shownSections"] as const)
        l[list] = l[list].filter((k) => k !== key);
      delete l.labels[key];
      delete l.emojis[key];
    }),
  );
  // Items are identified by their position within the row.
  const positions = row.items.map((_, i) => String(i));
  const reorder: Reorder = (order) => edit((r) => (r.items = order.map((i) => r.items[Number(i)])));
  const items = row.items.map((it, i) => {
    const node = item([
      el("span", { className: "name", textContent: it.title, title: it.url }),
      iconButton(`item:${row.id}:${i}:del`, "close", `Retirer ${it.title}`, () => edit((r) => r.items.splice(i, 1))),
    ]);
    return draggable(node, `items-${row.id}`, positions, String(i), reorder);
  });
  const card = el("div", { className: "card" }, [
    el("div", { className: "item" }, [
      field(`name:${row.id}`, row.name, "Nom de la rangée", 80, (v) =>
        void update((l) => {
          const r = l.customRows.find((x) => x.id === row.id);
          if (r && v) r.name = v;
          delete l.labels[key];
        }),
      ),
      remove,
    ]),
    ...items,
    addForm(row),
  ]);
  if (view.layout.liveRows) {
    card.append(
      field(`pl:${row.id}`, row.playlistId ?? "", "Playlist à afficher en direct (adresse ou identifiant)", 2000, (v) => {
        const id = v.match(/[?&]list=([\w-]+)/)?.[1] ?? v;
        edit((r) => (r.playlistId = id || null));
      }),
    );
  }
  return card;
}

function render() {
  const focused = (document.activeElement as HTMLElement | null)?.dataset?.focus;
  const l = view.layout;
  $("#home-preset").textContent = `Préréglage actif : ${PRESETS[l.preset]}`;
  $<HTMLInputElement>("#home-hide-bar").checked = l.tags.hideBar;
  $<HTMLInputElement>("#home-new-hide").checked = l.newSections === "hide";
  $<HTMLInputElement>("#home-live").checked = l.liveRows;
  renderSections();
  renderTags();
  $("#home-rows").replaceChildren(...l.customRows.map(rowCard));
  if (focused) document.querySelector<HTMLElement>(`[data-focus="${CSS.escape(focused)}"]`)?.focus();
}

// ---------------------------------------------------------------- init

export async function initHomeTab() {
  const tab = $("#tab-home");

  tab.querySelectorAll<HTMLButtonElement>("[data-preset]").forEach((b) => {
    b.onclick = () => void run(() => invoke("home_preset", { preset: b.dataset.preset }));
  });
  $<HTMLInputElement>("#home-hide-bar").onchange = (e) => {
    const v = (e.target as HTMLInputElement).checked;
    void update((l) => (l.tags.hideBar = v));
  };
  $<HTMLInputElement>("#home-new-hide").onchange = (e) => {
    const v = (e.target as HTMLInputElement).checked;
    void update((l) => (l.newSections = v ? "hide" : "show"));
  };
  $<HTMLInputElement>("#home-live").onchange = (e) => {
    const v = (e.target as HTMLInputElement).checked;
    void update((l) => (l.liveRows = v));
  };
  $("#home-add-row").onclick = () =>
    void update((l) => {
      const n = l.customRows.length;
      const id = `r${Date.now().toString(36)}`;
      addRow(l, { id, name: n ? `Épinglés ${n + 1}` : "Épinglés", items: [] });
      // Visible even under a preset that hides unknown sections.
      setVisible(l, CUSTOM + id, true);
    });

  $("#home-export").onclick = () =>
    void run(async () => status(`Exporté dans ${await invoke<string>("home_export")}`));
  const file = $<HTMLInputElement>("#home-file");
  $("#home-import").onclick = () => file.click();
  file.onchange = () => {
    const f = file.files?.[0];
    file.value = "";
    if (!f) return;
    if (f.size > MAX_FILE) return status("Fichier trop volumineux (256 Ko maximum).", true);
    void run(async () => {
      await invoke("home_import", { json: await f.text() });
      status("Disposition importée.");
    });
  };
  // Two clicks instead of window.confirm, which not every webview implements.
  const reset = $<HTMLButtonElement>("#home-reset");
  const label = reset.textContent!;
  let armed = 0;
  reset.onclick = () => {
    clearTimeout(armed);
    if (reset.textContent === label) {
      reset.textContent = "Cliquer encore pour confirmer";
      armed = window.setTimeout(() => (reset.textContent = label), 4000);
      return;
    }
    reset.textContent = label;
    void run(() => invoke("home_reset"));
  };

  await listen("home-changed", () => void refresh());
  await refresh();
}
