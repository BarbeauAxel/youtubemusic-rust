// Home page customization: marks sections and tags with `data-ytmr-key`, generates one style
// sheet from the layout, and watches the home container only while the home page is shown.
// Nothing of the site is moved or removed.

import { HOME } from "../selectors";
import { toast } from "./dom";
import { destroyEditUi, syncBar, syncToolbars, type Ctx } from "./edit";
import { CUSTOM, emptyLayout, isVisible, normalize, type HomeLayout } from "./model";
import { syncPinButton } from "./pin";
import { closeAddDialog, openAddDialog } from "./add";
import { apiReady, pageInfo } from "./innertube";
import { renderRows } from "./rows";

type Invoke = (cmd: string, args?: Record<string, unknown>) => Promise<unknown>;
interface Found {
  key: string;
  title: string;
}

const STORAGE = "ytmr.homeLayout";

export function createHome(invoke: Invoke, initial: HomeLayout | null) {
  const root = document.documentElement;
  let layout = initial ?? emptyLayout();
  try {
    // Newer than the copy embedded when the webview was created (survives page reloads).
    const stored = JSON.parse(localStorage.getItem(STORAGE) ?? "null");
    if (stored?.version === 1) layout = stored;
  } catch {
    /* storage unavailable: keep the embedded layout */
  }

  const style = document.createElement("style");
  style.id = "__ytmr_home_style";
  let observer: MutationObserver | null = null;
  let observed: Node | null = null;
  let editing = false;
  let reported = "";
  let noFilterTimer = 0;
  let missingTimer = 0;

  const browse = () => document.querySelector<HTMLElement & { browseId?: string }>(HOME.browse);
  const onHomePath = () => location.pathname === "/";
  const contentIsHome = () => (browse()?.browseId ?? HOME.browseId) === HOME.browseId;
  const contents = () => browse()?.querySelector(HOME.contents) ?? null;
  const isSection = (n: Element) => n.tagName.startsWith("YTMUSIC-") || n.classList.contains("ytmr-row");

  // ---------- style sheet ----------
  const q = (key: string) => `[data-ytmr-key="${key.replace(/["\\]/g, "\\$&")}"]`;

  function css(): string {
    const home = "html[data-ytmr-home]";
    const list = `${home} ${HOME.browse} ${HOME.contents}`;
    const chips = `${home} ${HOME.chipRow}`;
    // Breathing room under the search bar, whichever section comes first.
    const rules: string[] = [`${list}{padding-top:32px}`];
    // Sections: flex column + `order`, only when an order is saved.
    if (layout.sectionOrder.length) {
      rules.push(`${list}{display:flex!important;flex-direction:column}`, `${list}>*{order:10000}`);
      layout.sectionOrder.forEach((k, i) => rules.push(`${list}>${q(k)}{order:${i}}`));
    }
    const hidden = layout.hiddenSections.map((k) => `${list}>${q(k)}`);
    if (layout.newSections === "hide") {
      // Only elements we identified can be hidden by the policy.
      const kept = layout.shownSections.map((k) => `:not(${q(k)})`).join("");
      hidden.push(
        `html[data-ytmr-home]:not([data-ytmr-nofilter]) ${HOME.browse} ${HOME.contents}>[data-ytmr-key]:not([data-ytmr-key^="${CUSTOM}"])${kept}`,
      );
    }
    const hide = "{display:none!important}";
    // While editing, hidden blocks stay on screen, faded (`data-ytmr-off`).
    if (!editing) hidden.forEach((selector) => rules.push(selector + hide));
    // Tags.
    if (layout.tags.hideBar) rules.push(`${home} ${HOME.chipCloud}${editing ? "{opacity:.35}" : hide}`);
    if (layout.tags.order.length) {
      rules.push(`${chips}{display:flex!important}`, `${chips}>*{order:10000}`);
      layout.tags.order.forEach((k, i) => rules.push(`${chips}>${q(k)}{order:${i}}`));
    }
    if (!editing) layout.tags.hidden.forEach((k) => rules.push(`${chips}>${q(k)}${hide}`));
    // Renamed titles: the original text stays in the DOM (it is the key), only the display changes.
    rules.push(
      `${home} [data-ytmr-label]{font-size:0!important}`,
      `${home} [data-ytmr-label]>*{display:none!important}`,
      `${home} [data-ytmr-label]::after{content:attr(data-ytmr-label);font-size:var(--ytmr-fs,24px)}`,
      `${home} [data-ytmr-emoji]::before{content:attr(data-ytmr-emoji) "\\00a0"}`,
      `${home} [data-ytmr-label][data-ytmr-emoji]::before{font-size:var(--ytmr-fs,24px)}`,
    );
    if (editing) {
      const section = `${list}>[data-ytmr-key]`;
      const chip = `${chips}>[data-ytmr-key]`;
      const ours = ":not(.ytmr-tools):not(.ytmr-tag-tools)";
      rules.push(
        `${section},${chip}{position:relative;cursor:grab;user-select:none}`,
        `${section},${chip}>${HOME.chipBox}{outline:1px solid rgba(255,255,255,.35);transition:outline-color .15s,background-color .15s}`,
        `${section}{outline-offset:-4px;border-radius:12px}`,
        `${chip}>${HOME.chipBox}{border-radius:8px}`,
        `${section}:hover,${section}:focus-within,${chip}:hover>${HOME.chipBox},${chip}:focus-within>${HOME.chipBox}{outline:2px solid #fff;background-color:rgba(255,255,255,.04)}`,
        // The site's own content is inert: the whole block is the drag handle.
        `${section}>*${ours},${chip}>*${ours}{pointer-events:none}`,
        `${section}[data-ytmr-off]>*${ours},${chip}[data-ytmr-off]>*${ours}{opacity:.35}`,
        `${section}:hover>.ytmr-tools,${section}:focus-within>.ytmr-tools,${chip}:hover>.ytmr-tag-tools,${chip}:focus-within>.ytmr-tag-tools{opacity:1!important}`,
        // Lifted block: above its neighbours, opaque, with a shadow.
        `${section}[data-ytmr-dragging]{z-index:30;cursor:grabbing;outline:2px solid #fff;background-color:#181818!important;box-shadow:0 24px 60px rgba(0,0,0,.75)}`,
        `${chip}[data-ytmr-dragging]{z-index:30;cursor:grabbing}`,
        `${chip}[data-ytmr-dragging]>${HOME.chipBox}{outline:2px solid #fff;box-shadow:0 10px 24px rgba(0,0,0,.8)}`,
        `${section}[data-ytmr-dragging]>.ytmr-tools,${chip}[data-ytmr-dragging]>.ytmr-tag-tools{opacity:0!important}`,
      );
    }
    return rules.join("\n");
  }

  function restyle() {
    const text = css();
    if (style.textContent !== text) style.textContent = text;
    if (!style.isConnected) root.appendChild(style);
  }

  // ---------- marking ----------
  function mark(): { sections: Found[]; tags: Found[] } {
    const sections: Found[] = [];
    const list = contents();
    if (list) renderRows(list, layout, editing, removeItem, addTo);
    const used = new Map<string, number>();
    for (const node of list ? [...list.children].filter(isSection) : []) {
      const s = node as HTMLElement;
      if (s.classList.contains("ytmr-row")) continue;
      const titleEl = s.querySelector<HTMLElement>(HOME.sectionTitle);
      const title = titleEl?.textContent?.trim() ?? "";
      let key = normalize(title) || `type:${s.tagName.toLowerCase()}`;
      const n = (used.get(key) ?? 0) + 1;
      used.set(key, n);
      if (n > 1) key = `${key} #${n}`;
      if (s.dataset.ytmrKey !== key) s.dataset.ytmrKey = key;
      if (titleEl) {
        // A prefix of its own: the title (and its link) stays as the site made it.
        const emoji = layout.emojis?.[key];
        if (!emoji) titleEl.removeAttribute("data-ytmr-emoji");
        else if (titleEl.getAttribute("data-ytmr-emoji") !== emoji) titleEl.setAttribute("data-ytmr-emoji", emoji);
        const label = layout.labels[key];
        if (label) {
          if (!titleEl.hasAttribute("data-ytmr-label")) {
            titleEl.style.setProperty("--ytmr-fs", getComputedStyle(titleEl).fontSize);
          }
          if (titleEl.getAttribute("data-ytmr-label") !== label) titleEl.setAttribute("data-ytmr-label", label);
        } else titleEl.removeAttribute("data-ytmr-label");
      }
      const fallback = s.tagName.includes("TASTEBUILDER") ? "Suggestions d'artistes" : s.tagName.toLowerCase();
      sections.push({ key, title: title || fallback });
    }
    const tags: Found[] = [];
    for (const chip of browse()?.querySelectorAll<HTMLElement>(`${HOME.chipRow} > ${HOME.chip}`) ?? []) {
      const title = chip.querySelector(HOME.chipText)?.textContent?.trim() ?? "";
      const key = normalize(title);
      if (!key) continue;
      if (chip.dataset.ytmrKey !== key) chip.dataset.ytmrKey = key;
      tags.push({ key, title });
    }
    return { sections, tags };
  }

  /** Gives our rows the same horizontal position and width as the site's own shelves. */
  function alignRows() {
    const list = contents();
    if (!list) return;
    // Hidden shelves have no box; with none visible the rows keep their centred default.
    const items = [...list.querySelectorAll<HTMLElement>(HOME.shelfItems)].find((n) => n.offsetWidth);
    const rect = items?.getBoundingClientRect();
    const left = rect ? rect.left - list.getBoundingClientRect().left : null;
    for (const row of list.querySelectorAll<HTMLElement>(":scope > .ytmr-row")) {
      // While editing, a row spans the list like a site section (same frame); the
      // position of its content then comes from padding instead of margin.
      // Inline, because the site's reset overrides the margin and padding of `:host`.
      const box = {
        paddingTop: "28px",
        paddingBottom: "16px",
        marginBottom: "24px",
        boxSizing: "border-box",
        marginLeft: editing ? "0px" : left === null ? "" : `${left}px`,
        width: editing ? "100%" : rect ? `${rect.width}px` : "",
        paddingLeft: editing && rect ? `${left}px` : "",
        paddingRight: editing && rect ? `${list.getBoundingClientRect().width - left! - rect.width}px` : "",
      };
      for (const [name, value] of Object.entries(box) as [keyof typeof box, string][]) {
        if (row.style[name] !== value) row.style[name] = value;
      }
    }
  }
  addEventListener("resize", () => {
    if (root.hasAttribute("data-ytmr-home")) alignRows();
  });

  function clearMarks() {
    root.removeAttribute("data-ytmr-home");
    const b = browse();
    b?.querySelectorAll(".ytmr-row").forEach((n) => n.remove());
    b?.querySelectorAll("[data-ytmr-key]").forEach((n) => n.removeAttribute("data-ytmr-key"));
    b?.querySelectorAll("[data-ytmr-label]").forEach((n) => n.removeAttribute("data-ytmr-label"));
  }

  function report(sections: Found[], tags: Found[], onHome: boolean) {
    const signature = JSON.stringify([sections, tags, onHome]);
    if (signature === reported) return;
    reported = signature;
    invoke("home_registry_report", { sections, tags, onHome }).catch(() => {});
  }

  /** Never leave the home empty because titles did not match (other language, renamed section). */
  function guardEmptyHome(keys: string[]) {
    if (layout.newSections !== "hide" || !keys.length || keys.some((k) => isVisible(layout, k))) {
      clearTimeout(noFilterTimer);
      noFilterTimer = 0;
      root.removeAttribute("data-ytmr-nofilter");
    } else if (!noFilterTimer && !root.hasAttribute("data-ytmr-nofilter")) {
      noFilterTimer = window.setTimeout(() => {
        noFilterTimer = 0;
        root.setAttribute("data-ytmr-nofilter", "");
        console.warn("[ytmr] no section matches the layout: showing everything");
      }, 4000);
    }
  }

  /** Fetches the missing covers of pinned items, once per address and per page load. */
  const looked = new Set<string>();
  async function fillCovers() {
    const missing = layout.customRows.flatMap((r) => r.items).filter((i) => !i.cover && !looked.has(i.url));
    // Not ready: the next change of the page tries again.
    if (!missing.length || !apiReady()) return;
    missing.forEach((i) => looked.add(i.url));
    const found = new Map<string, { title: string; cover: string }>();
    await Promise.all(
      missing.map((i) =>
        pageInfo(i.url).then(
          (info) => info.cover && found.set(i.url, info),
          (e) => console.warn("[ytmr] no cover for a pinned item:", e?.message),
        ),
      ),
    );
    if (!found.size) return;
    await update((l) => {
      for (const item of l.customRows.flatMap((r) => r.items)) {
        const info = found.get(item.url);
        if (!info) continue;
        item.cover = info.cover;
        // Placeholder names given to pasted addresses.
        if (info.title && ["Playlist", "Album", "Artiste", "Page"].includes(item.title)) item.title = info.title;
      }
    });
  }

  function apply() {
    void fillCovers();
    const found = mark();
    restyle();
    alignRows();
    report(found.sections, found.tags, true);
    guardEmptyHome(found.sections.map((s) => s.key));
    if (editing) {
      syncToolbars(ctx);
      syncBar(ctx);
    }
  }

  // ---------- home lifecycle ----------
  const pinButton = () => syncPinButton(() => layout, update);

  function leave() {
    closeAddDialog();
    setEditing(false);
    clearMarks();
    report([], [], false);
  }

  function refresh() {
    pinButton();
    if (onHomePath() && contentIsHome()) {
      root.setAttribute("data-ytmr-home", "");
      apply();
    } else if (!contentIsHome()) {
      // The content has been replaced by another page.
      leave();
      if (!onHomePath()) stop();
    }
  }

  function observe(target: Node) {
    if (observed === target) return;
    observer?.disconnect();
    observed = target;
    observer = new MutationObserver(() => {
      // At startup, narrow the observation as soon as the container exists.
      const b = browse();
      if (b && observed === root) observe(b);
      // Synchronous: the callback runs before the next paint, so nothing flashes.
      refresh();
    });
    observer.observe(target, { subtree: true, childList: true, characterData: true });
  }

  function stop() {
    observer?.disconnect();
    observer = null;
    observed = null;
  }

  function onNavigate() {
    clearTimeout(missingTimer);
    if (onHomePath()) {
      reported = "";
      observe(browse() ?? root);
      refresh();
      missingTimer = window.setTimeout(() => {
        if (onHomePath() && !contents()) console.warn("[ytmr] section container not found: check HOME selectors");
      }, 10_000);
    } else {
      setEditing(false);
      refresh();
      // Fallback when the new page does not reuse the browse element (search, player…).
      missingTimer = window.setTimeout(() => {
        if (!onHomePath()) {
          leave();
          stop();
        }
        pinButton();
      }, 1200);
    }
  }

  // ---------- updates ----------
  async function update(mutate: (l: HomeLayout) => void): Promise<boolean> {
    const next = JSON.parse(JSON.stringify(layout)) as HomeLayout;
    mutate(next);
    try {
      setLayout((await invoke("home_layout_set", { layout: next })) as HomeLayout);
      return true;
    } catch (e) {
      console.warn("[ytmr] layout refused:", e);
      toast(`Impossible d'enregistrer : ${String(e)}`);
      return false;
    }
  }

  function removeItem(rowId: string, index: number) {
    void update((l) => {
      l.customRows.find((r) => r.id === rowId)?.items.splice(index, 1);
    });
  }

  function addTo(rowId: string) {
    const row = layout.customRows.find((r) => r.id === rowId);
    if (!row) return;
    openAddDialog(layout.labels[CUSTOM + rowId] ?? row.name, (item) =>
      update((l) => {
        const target = l.customRows.find((r) => r.id === rowId);
        if (target && !target.items.some((i) => i.url === item.url)) target.items.push(item);
      }),
    );
  }

  function setLayout(next: HomeLayout) {
    if (!next || next.version !== 1 || JSON.stringify(next) === JSON.stringify(layout)) return;
    layout = next;
    try {
      localStorage.setItem(STORAGE, JSON.stringify(layout));
    } catch {
      /* not persisted in the page: Rust still has it */
    }
    root.removeAttribute("data-ytmr-nofilter");
    restyle();
    document.querySelector(".ytmr-pin")?.remove();
    refresh();
  }

  // ---------- edit mode ----------
  const rank = (key: string) => {
    const i = layout.tags.order.indexOf(key);
    return i < 0 ? 10_000 : i;
  };

  const ctx: Ctx = {
    layout: () => layout,
    update,
    sections: () =>
      [...(contents()?.children ?? [])]
        .filter((n): n is HTMLElement => n instanceof HTMLElement && !!n.dataset.ytmrKey)
        .map((n, i) => ({ n, i, o: Number(getComputedStyle(n).order) || 0 }))
        .sort((a, b) => a.o - b.o || a.i - b.i)
        .map((x) => x.n),
    tags: () => mark().tags.sort((a, b) => rank(a.key) - rank(b.key)),
    exit: () => setEditing(false),
  };

  function setEditing(on: boolean) {
    if (on === editing || (on && !(onHomePath() && contentIsHome()))) return;
    editing = on;
    root.toggleAttribute("data-ytmr-edit", on);
    if (!on) destroyEditUi(contents());
    restyle();
    if (on || root.hasAttribute("data-ytmr-home")) apply();
  }

  addEventListener(
    "keydown",
    (e) => {
      if (e.ctrlKey && e.shiftKey && e.code === "KeyE") {
        e.preventDefault();
        setEditing(!editing);
      } else if (e.key === "Escape" && editing && !document.querySelector("[data-ytmr-dragging], .ytmr-add") && !(e.composedPath()[0] instanceof HTMLInputElement)) {
        setEditing(false);
      }
    },
    true,
  );

  // ---------- navigation (no polling) ----------
  for (const name of ["pushState", "replaceState"] as const) {
    const original = history[name].bind(history);
    history[name] = (...args: Parameters<History["pushState"]>) => {
      const before = location.pathname + location.search;
      original(...args);
      if (location.pathname + location.search !== before) queueMicrotask(onNavigate);
    };
  }
  addEventListener("popstate", () => queueMicrotask(onNavigate));

  // Start before anything is rendered, so hidden sections never flash.
  restyle();
  if (onHomePath()) {
    root.setAttribute("data-ytmr-home", "");
    observe(root);
  }
  document.addEventListener("DOMContentLoaded", onNavigate, { once: true });

  invoke("home_layout_get").then(
    (l) => setLayout(l as HomeLayout),
    () => {},
  );

  function debugHome() {
    const found = mark();
    console.info(
      `[ytmr] home: path=${location.pathname} browseId=${browse()?.browseId} observing=${!!observer} preset=${layout.preset}`,
    );
    console.table(
      found.sections.map((s) => ({ ...s, visible: isVisible(layout, s.key), label: layout.labels[s.key] ?? "" })),
    );
    console.table(
      found.tags.map((t) => ({ ...t, visible: !layout.tags.hideBar && !layout.tags.hidden.includes(t.key) })),
    );
    if (!contents()) console.warn("[ytmr] section container not found: check HOME selectors");
    return { ...found, layout };
  }

  return { setLayout, toggleEdit: () => setEditing(!editing), debugHome };
}
