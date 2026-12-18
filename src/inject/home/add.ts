// "+ Ajouter" dialog of a custom row: the playlists listed in the site's sidebar (signed in),
// or a pasted address. Titles come from YouTube: textContent only.

import { HOME } from "../selectors";
import { button, el, shadowHost, toast, UI_CSS } from "./dom";
import type { PinnedItem } from "./model";
import { pinnableUrl } from "./pin";

const CSS = `${UI_CSS}
.veil { position: fixed; inset: 0; z-index: 3500; background: rgba(0,0,0,.65); display: grid; place-items: center; }
.box { width: min(440px, 92vw); max-height: 80vh; display: flex; flex-direction: column; gap: 12px; background: #212121; border: 1px solid rgba(255,255,255,.12); border-radius: 12px; padding: 20px; box-shadow: 0 16px 48px rgba(0,0,0,.7); }
h2 { margin: 0; font-size: 18px; }
p { margin: 0; color: #aaa; font-size: 13px; }
.list { overflow-y: auto; display: flex; flex-direction: column; gap: 4px; min-height: 0; }
.list button { justify-content: flex-start; flex: none; overflow: hidden; }
input { flex: none; }
.actions { display: flex; justify-content: flex-end; gap: 8px; }
`;

interface Entry extends Element {
  data?: {
    formattedTitle?: { runs?: { text?: string }[] };
    navigationEndpoint?: { browseEndpoint?: { browseId?: string } };
  };
}

/** The user's playlists as the sidebar lists them; empty when signed out or if the DOM changed. */
export function sidebarPlaylists(): PinnedItem[] {
  const found = new Map<string, PinnedItem>();
  for (const entry of document.querySelectorAll<Entry>(HOME.guideEntry)) {
    const browseId = entry.data?.navigationEndpoint?.browseEndpoint?.browseId ?? "";
    const title = entry.data?.formattedTitle?.runs?.map((r) => r.text ?? "").join("").trim();
    if (!browseId.startsWith("VL") || !title) continue;
    const url = `https://music.youtube.com/playlist?list=${encodeURIComponent(browseId.slice(2))}`;
    found.set(url, { url, title: title.slice(0, 200), cover: "" });
  }
  return [...found.values()];
}

export const closeAddDialog = () => document.querySelector(".ytmr-add")?.remove();

export function openAddDialog(rowName: string, add: (item: PinnedItem) => Promise<boolean>) {
  closeAddDialog();
  const [host, root] = shadowHost("ytmr-add", CSS);
  // Typing here must not reach the player's keyboard shortcuts.
  for (const type of ["keydown", "keyup", "keypress"]) host.addEventListener(type, (e) => e.stopPropagation());

  const choose = async (item: PinnedItem) => {
    if (!(await add(item))) return;
    closeAddDialog();
    toast(`Ajouté dans « ${rowName} »`);
  };
  const address = el("input");
  address.placeholder = "Adresse : https://music.youtube.com/playlist?list=…";
  const title = el("input");
  title.placeholder = "Titre (facultatif)";
  title.maxLength = 200;
  const submit = () => {
    const url = pinnableUrl(address.value.trim());
    if (!url) return toast("Collez l'adresse d'une playlist, d'un album ou d'un artiste YouTube Music");
    const kind = url.includes("/playlist?") ? "Playlist" : url.includes("/browse/") ? "Album" : "Artiste";
    void choose({ url, title: title.value.trim() || kind, cover: "" });
  };
  host.addEventListener("keydown", (e) => {
    if (e.key === "Escape") closeAddDialog();
  });
  address.addEventListener("keydown", (e) => e.key === "Enter" && submit());
  title.addEventListener("keydown", (e) => e.key === "Enter" && submit());

  const playlists = sidebarPlaylists();
  const list = el("div", { class: "list" }, ...playlists.map((p) => button(p.title, p.title, () => void choose(p))));
  const veil = el(
    "div",
    { class: "veil" },
    el(
      "div",
      { class: "box" },
      el("h2", { text: `Ajouter à « ${rowName} »` }),
      ...(playlists.length ? [el("p", { text: "Vos playlists" }), list, el("p", { text: "ou collez une adresse" })] : []),
      address,
      title,
      el("div", { class: "actions" }, button("Annuler", "Annuler", closeAddDialog), button("Ajouter", "Ajouter", submit, "primary")),
    ),
  );
  veil.addEventListener("click", (e) => e.target === veil && closeAddDialog());
  root.append(veil);
  document.documentElement.append(host);
  address.focus();
}
