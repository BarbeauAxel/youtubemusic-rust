// "Pin to home" button on playlist, album and artist pages. A floating element of our own,
// so nothing is inserted into the site's page header.

import { HOME } from "../selectors";
import { button, el, shadowHost, toast, UI_CSS } from "./dom";
import { CUSTOM, type HomeLayout, type PinnedItem } from "./model";

type Update = (mutate: (l: HomeLayout) => void) => Promise<boolean>;

const CSS = `${UI_CSS}
div { position: fixed; right: 24px; bottom: 96px; z-index: 2000; display: flex; flex-direction: column; gap: 6px; align-items: flex-end; }
button { height: 36px; padding: 0 14px; box-shadow: 0 4px 14px rgba(0,0,0,.5); }
`;

const browseId = (): string =>
  (document.querySelector(HOME.browse) as (Element & { browseId?: string }) | null)?.browseId ?? "";

/** Canonical URL of the current page if it can be pinned. */
export function pinnableUrl(): string | null {
  const base = "https://music.youtube.com";
  const list = new URLSearchParams(location.search).get("list");
  if (location.pathname === "/playlist" && list) return `${base}/playlist?list=${encodeURIComponent(list)}`;
  if (location.pathname.startsWith("/browse/MPRE")) return `${base}${location.pathname}`;
  if (location.pathname.startsWith("/channel/") || location.pathname.startsWith("/@")) {
    const id = browseId();
    return id.startsWith("UC") ? `${base}/channel/${encodeURIComponent(id)}` : null;
  }
  return null;
}

function pageItem(url: string): PinnedItem {
  const header = [...document.querySelectorAll<HTMLElement>(HOME.pageHeader)].find((h) => h.offsetParent !== null);
  const title = header?.querySelector(HOME.headerTitle)?.textContent?.trim() || document.title;
  const src = header?.querySelector<HTMLImageElement>(HOME.headerImage)?.src ?? "";
  return { url, title: title.slice(0, 200), cover: src.startsWith("https:") ? src : "" };
}

export function newRowId(): string {
  return `r${Date.now().toString(36)}${Math.floor(Math.random() * 1000)}`;
}

export function syncPinButton(layout: () => HomeLayout, update: Update) {
  const url = pinnableUrl();
  const old = document.querySelector<HTMLElement>(".ytmr-pin");
  if (!url) return old?.remove();
  if (old?.dataset.ytmrUrl === url) return;
  old?.remove();

  const [host, root] = shadowHost("ytmr-pin", CSS);
  host.dataset.ytmrUrl = url;
  const box = el("div");
  const pin = async (rowId: string | null) => {
    const item = pageItem(url);
    let name = "";
    const ok = await update((l) => {
      let row = l.customRows.find((r) => r.id === rowId);
      if (!row) {
        const n = l.customRows.length;
        row = { id: newRowId(), name: n ? `Épinglés ${n + 1}` : "Épinglés", items: [] };
        l.customRows.push(row);
      }
      if (!row.items.some((i) => i.url === url)) row.items.push(item);
      // A pinned item must be visible, even if rows were hidden by a preset.
      const key = CUSTOM + row.id;
      l.hiddenSections = l.hiddenSections.filter((k) => k !== key);
      name = row.name;
    });
    if (ok) toast(`Épinglé dans « ${name} »`);
    menu(false);
  };
  const menu = (opened: boolean) => {
    const rows = layout().customRows;
    const choices = opened
      ? [
          ...rows.map((r) => button(r.name, `Épingler dans ${r.name}`, () => void pin(r.id))),
          button("+ Nouvelle rangée", "Créer une rangée", () => void pin(null)),
        ]
      : [];
    const main = button(
      "📌 Épingler à l'accueil",
      "Épingler à l'accueil",
      () => (layout().customRows.length === 0 ? void pin(null) : menu(!opened)),
      "primary",
    );
    box.replaceChildren(...choices, main);
  };
  menu(false);
  root.append(box);
  document.documentElement.append(host);
}
