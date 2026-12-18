// The internal API the site itself uses: covers of pinned items, and EXPERIMENTAL playlist content.
// It changes without notice: everything about it stays in this file, and any failure makes the
// caller fall back to plain shortcuts.

import { HOME } from "../selectors";

export interface Track {
  videoId: string;
  title: string;
  artist: string;
  cover: string;
}

const TTL = 5 * 60_000;
const cache = new Map<string, { at: number; tracks: Promise<Track[]> }>();

export function parseTracks(json: unknown, max = 30): Track[] {
  const out: Track[] = [];
  // The response shape is undocumented: walk it and pick the list items.
  const walk = (o: any) => {
    if (!o || typeof o !== "object" || out.length >= max) return;
    const item = o.musicResponsiveListItemRenderer;
    if (item) {
      const text = (i: number): string =>
        (item.flexColumns?.[i]?.musicResponsiveListItemFlexColumnRenderer?.text?.runs ?? [])
          .map((r: any) => r.text)
          .join("");
      const videoId = item.playlistItemData?.videoId;
      const thumbs = item.thumbnail?.musicThumbnailRenderer?.thumbnail?.thumbnails ?? [];
      if (videoId && text(0)) {
        out.push({ videoId, title: text(0), artist: text(1), cover: thumbs.at(-1)?.url ?? "" });
      }
      return;
    }
    Object.values(o).forEach(walk);
  };
  walk(json);
  return out;
}

/** False while the site is still booting: asking then would fail. */
export const apiReady = () => typeof (document.querySelector(HOME.app) as any)?.networkManager?.fetch === "function";

/** The app's own client signs the request when the user is signed in (private playlists). */
async function browse(browseId: string): Promise<any> {
  const app = document.querySelector(HOME.app) as any;
  if (typeof app?.networkManager?.fetch === "function") {
    return app.networkManager.fetch("/browse", { browseId });
  }
  const context = (window as any).ytcfg?.get?.("INNERTUBE_CONTEXT");
  if (!context) throw new Error("no API context");
  const r = await fetch("/youtubei/v1/browse?prettyPrint=false", {
    method: "POST",
    credentials: "same-origin",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ context, browseId }),
  });
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
  return r.json();
}

async function load(playlistId: string): Promise<Track[]> {
  const tracks = parseTracks(await browse(`VL${playlistId}`));
  if (!tracks.length) throw new Error("no track found in the response");
  return tracks;
}

/** Title and cover of a pinnable page (playlist, album or artist). Empty strings when unknown. */
export async function pageInfo(url: string): Promise<{ title: string; cover: string }> {
  const u = new URL(url);
  const list = u.searchParams.get("list");
  const json = await browse(list ? `VL${list}` : u.pathname.split("/").pop()!);
  const meta = json?.microformat?.microformatDataRenderer;
  const thumbs =
    meta?.thumbnail?.thumbnails ?? json?.background?.musicThumbnailRenderer?.thumbnail?.thumbnails ?? [];
  const cover: string = thumbs.at(-1)?.url ?? "";
  // Only the hosts Rust accepts, so that one odd cover cannot refuse the whole layout.
  const known = /^https:\/\/[\w.-]+\.(googleusercontent\.com|ggpht\.com|ytimg\.com|gstatic\.com)\//.test(cover);
  return { title: String(meta?.title ?? "").slice(0, 200), cover: known && cover.length <= 2000 ? cover : "" };
}

export function playlistTracks(playlistId: string): Promise<Track[]> {
  const hit = cache.get(playlistId);
  if (hit && Date.now() - hit.at < TTL) return hit.tracks;
  const tracks = load(playlistId);
  cache.set(playlistId, { at: Date.now(), tracks });
  tracks.catch(() => cache.delete(playlistId));
  return tracks;
}
