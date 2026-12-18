// Pure logic shared by the home customization modules (mirrors src-tauri/src/home.rs).

export interface PinnedItem {
  url: string;
  title: string;
  cover: string;
}
export interface CustomRow {
  id: string;
  name: string;
  items: PinnedItem[];
  playlistId?: string | null;
}
export interface HomeLayout {
  version: number;
  preset: "default" | "minimal" | "complete" | "custom";
  sectionOrder: string[];
  hiddenSections: string[];
  shownSections: string[];
  labels: Record<string, string>;
  emojis: Record<string, string>;
  tags: { hideBar: boolean; hidden: string[]; order: string[] };
  newSections: "show" | "hide";
  customRows: CustomRow[];
  liveRows: boolean;
}

export const CUSTOM = "custom:";

export const emptyLayout = (): HomeLayout => ({
  version: 1,
  preset: "default",
  sectionOrder: [],
  hiddenSections: [],
  shownSections: [],
  labels: {},
  emojis: {},
  tags: { hideBar: false, hidden: [], order: [] },
  newSections: "show",
  customRows: [],
  liveRows: false,
});

/** Stable key of a title: no accents, case, punctuation or emoji. */
export function normalize(title: string): string {
  return title
    .normalize("NFD")
    .replace(/\p{Diacritic}/gu, "")
    .toLowerCase()
    .replace(/[^\p{L}\p{N}]+/gu, " ")
    .trim()
    .slice(0, 150);
}

export function isVisible(l: HomeLayout, key: string): boolean {
  if (l.hiddenSections.includes(key)) return false;
  return l.newSections === "show" || key.startsWith(CUSTOM) || l.shownSections.includes(key);
}

/** Saved keys (even absent ones) followed by the keys seen for the first time. */
export function fullOrder(saved: string[], present: string[]): string[] {
  return [...new Set([...saved, ...present])];
}

export function moveKey(order: string[], key: string, target: string, after: boolean): string[] {
  if (key === target) return order;
  const out = order.filter((k) => k !== key);
  const i = out.indexOf(target);
  out.splice(i < 0 ? out.length : i + (after ? 1 : 0), 0, key);
  return out;
}

/** A new row starts at the top of the home page. */
export function addRow(l: HomeLayout, row: CustomRow) {
  l.customRows.push(row);
  l.sectionOrder = [CUSTOM + row.id, ...l.sectionOrder];
}

export function setVisible(l: HomeLayout, key: string, visible: boolean) {
  l.hiddenSections = l.hiddenSections.filter((k) => k !== key);
  l.shownSections = l.shownSections.filter((k) => k !== key);
  (visible ? l.shownSections : l.hiddenSections).push(key);
}
