import { HOME } from "../selectors";

/** The site's own endpoint for a music.youtube.com URL, when we can tell. */
export function endpointFor(url: string): object | null {
  const u = new URL(url);
  const list = u.searchParams.get("list");
  const video = u.searchParams.get("v");
  if (u.pathname === "/watch" && video) {
    return { watchEndpoint: list ? { videoId: video, playlistId: list } : { videoId: video } };
  }
  if (u.pathname === "/playlist" && list) return { browseEndpoint: { browseId: `VL${list}` } };
  const m = /^\/(?:browse|channel)\/([\w-]+)/.exec(u.pathname);
  return m ? { browseEndpoint: { browseId: m[1] } } : null;
}

/** Opens a page through the site's router (no reload); full load only as a last resort. */
export function open(url: string) {
  if (!url.startsWith("https://music.youtube.com/")) return;
  const endpoint = endpointFor(url);
  const app = document.querySelector(HOME.app);
  if (endpoint && app) {
    app.dispatchEvent(new CustomEvent("yt-navigate", { bubbles: true, composed: true, detail: { endpoint } }));
  } else {
    location.assign(url);
  }
}
