// EXPERIMENTAL: playlist content through the internal API the site itself uses (same origin, same
// cookies). It changes without notice: everything about it stays in this file, and any failure
// makes the caller fall back to plain shortcuts.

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

async function load(playlistId: string): Promise<Track[]> {
  const context = (window as any).ytcfg?.get?.("INNERTUBE_CONTEXT");
  if (!context) throw new Error("no API context");
  const r = await fetch("/youtubei/v1/browse?prettyPrint=false", {
    method: "POST",
    credentials: "same-origin",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ context, browseId: `VL${playlistId}` }),
  });
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
  const tracks = parseTracks(await r.json());
  if (!tracks.length) throw new Error("no track found in the response");
  return tracks;
}

export function playlistTracks(playlistId: string): Promise<Track[]> {
  const hit = cache.get(playlistId);
  if (hit && Date.now() - hit.at < TTL) return hit.tracks;
  const tracks = load(playlistId);
  cache.set(playlistId, { at: Date.now(), tracks });
  tracks.catch(() => cache.delete(playlistId));
  return tracks;
}
