// User-created rows of pinned shortcuts, drawn to look like the site's carousels.
// They are OUR elements appended to the section container; the site's nodes are never moved.

import { button, el, iconButton, shadowHost, UI_CSS } from "./dom";
import { playlistTracks } from "./innertube";
import { CUSTOM, type CustomRow, type HomeLayout } from "./model";
import { open } from "./navigate";

const ROW_CSS = `${UI_CSS}
/* Centred like the site by default; alignRows() copies the exact box of a visible shelf. */
:host { display: block; margin: 24px auto 40px; width: calc(100% - 196px); }
h2 { margin: 0 0 16px; font-size: 24px; font-weight: 700; }
ul { display: flex; gap: 24px; margin: 0; padding: 0 0 8px; list-style: none; overflow-x: auto; scrollbar-width: thin; }
li { flex: none; width: 180px; position: relative; }
a { display: block; color: #fff; text-decoration: none; cursor: pointer; }
.cover { width: 180px; height: 180px; border-radius: 4px; background: #2a2a2a center / cover no-repeat; display: grid; place-items: center; font-size: 48px; }
.artist .cover { border-radius: 50%; }
.title { margin-top: 10px; font-size: 14px; font-weight: 500; overflow: hidden; display: -webkit-box; -webkit-line-clamp: 2; -webkit-box-orient: vertical; }
.sub { color: #aaa; font-size: 13px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.add { width: 180px; height: 180px; flex-direction: column; border-radius: 8px; border: 1px dashed rgba(255,255,255,.4); background: none; pointer-events: auto; font-size: 14px; }
.add b { font-size: 40px; font-weight: 300; line-height: 1; }
.remove { position: absolute; top: 6px; right: 6px; opacity: 0; pointer-events: auto; background: rgba(0,0,0,.7); }
li:hover .remove, .remove:focus-visible { opacity: 1; }
:host([data-ytmr-editing]) { margin-top: 36px; }
:host([data-ytmr-dragging]) > .ytmr-tools { opacity: 0 !important; }
:host([data-ytmr-editing]) > :not(.ytmr-tools) { pointer-events: none; }
:host([data-ytmr-off]) > :not(.ytmr-tools) { opacity: .35; }
:host(:hover) > .ytmr-tools, :host(:focus-within) > .ytmr-tools { opacity: 1 !important; }
`;

interface Card {
  url: string;
  title: string;
  sub?: string;
  cover: string;
  onRemove?: () => void;
}

function card(c: Card): HTMLLIElement {
  const cover = el("div", { class: "cover", text: c.cover ? "" : "♪" });
  if (c.cover) cover.style.backgroundImage = `url(${JSON.stringify(c.cover)})`;
  const a = el(
    "a",
    {},
    cover,
    el("div", { class: "title", text: c.title }),
    el("div", { class: "sub", text: c.sub ?? "" }),
  );
  a.href = c.url;
  a.addEventListener("click", (e) => {
    e.preventDefault();
    open(c.url);
  });
  const li = el("li", { class: c.url.includes("/channel/") ? "artist" : "" }, a);
  if (c.onRemove) {
    const remove = iconButton("close", "Retirer", c.onRemove);
    remove.classList.add("remove");
    li.append(remove);
  }
  return li;
}

function addTile(onAdd: () => void): HTMLLIElement {
  const tile = button("", "Ajouter une playlist, un album ou un artiste", onAdd, "add");
  tile.append(el("b", { text: "+" }), el("span", { text: "Ajouter" }));
  return el("li", {}, tile);
}

function build(row: CustomRow, layout: HomeLayout, editing: boolean, removeItem: (i: number) => void, onAdd: () => void) {
  const [host, root] = shadowHost("ytmr-row", ROW_CSS);
  const list = el("ul");
  list.append(
    ...row.items.map((it, i) => card({ ...it, onRemove: editing ? () => removeItem(i) : undefined })),
    addTile(onAdd),
  );
  const key = CUSTOM + row.id;
  const title = [layout.emojis?.[key], layout.labels[key] ?? row.name].filter(Boolean).join(" ");
  root.append(el("h2", { text: title }), list);
  if (layout.liveRows && row.playlistId && !editing) {
    const playlistId = row.playlistId;
    playlistTracks(playlistId).then(
      (tracks) =>
        list.replaceChildren(
          ...tracks.map((t) =>
            card({
              url: `https://music.youtube.com/watch?v=${encodeURIComponent(t.videoId)}&list=${encodeURIComponent(playlistId)}`,
              title: t.title,
              sub: t.artist,
              cover: t.cover,
            }),
          ),
        ),
      // Falls back to the shortcuts already drawn.
      (e) => console.warn("[ytmr] playlist content unavailable:", e.message),
    );
  }
  return host;
}

/** Creates, updates or removes our rows. Idempotent: only rebuilds what changed. */
export function renderRows(
  contents: Element,
  layout: HomeLayout,
  editing: boolean,
  removeItem: (rowId: string, index: number) => void,
  addTo: (rowId: string) => void,
) {
  const wanted = new Map(layout.customRows.map((r) => [r.id, r]));
  const existing = new Map<string, HTMLElement>();
  contents.querySelectorAll<HTMLElement>(":scope > .ytmr-row").forEach((n) => {
    const id = n.dataset.ytmrRow ?? "";
    if (wanted.has(id)) existing.set(id, n);
    else n.remove();
  });
  for (const [id, row] of wanted) {
    const signature = JSON.stringify([row, layout.labels[CUSTOM + id], layout.emojis?.[CUSTOM + id], layout.liveRows, editing]);
    const old = existing.get(id);
    if (old?.dataset.ytmrSig === signature) continue;
    const node = build(row, layout, editing, (i) => removeItem(id, i), () => addTo(id));
    node.dataset.ytmrRow = id;
    node.dataset.ytmrSig = signature;
    node.dataset.ytmrKey = CUSTOM + id;
    if (old) old.replaceWith(node);
    else contents.append(node);
  }
}
