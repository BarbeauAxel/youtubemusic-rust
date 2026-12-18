// Injected into https://music.youtube.com (initialization script).
// Event driven: no polling once the player bar is found. State goes to Rust only when it changed;
// position is sent at most once per second.

import { createHome } from "./home";
import type { HomeLayout } from "./home/model";
import { AD_HIDE_CSS, LIKE_ATTR, SEL } from "./selectors";

interface Cfg {
  blockAds: boolean;
  customCss: string;
}

interface Report {
  videoId: string;
  title: string;
  artist: string;
  album: string;
  cover: string;
  duration: number;
  position: number;
  playing: boolean;
  volume: number;
  like: string;
}

declare global {
  interface Window {
    __YTMR_CFG__?: Cfg;
    __YTMR_HOME__?: HomeLayout;
    __ytmr?: unknown;
    __TAURI_INTERNALS__?: { invoke: (cmd: string, args?: unknown) => Promise<unknown> };
  }
}

function main() {
  if (window.top !== window || location.hostname !== "music.youtube.com") return;
  if (window.__ytmr) return;

  const $ = <T extends Element = HTMLElement>(s: string) => document.querySelector<T>(s);
  const video = () => $<HTMLVideoElement>(SEL.video);
  const player = () =>
    $<HTMLElement & { setVolume?: (v: number) => void; getVolume?: () => number }>(SEL.moviePlayer);

  // ---------- reading state ----------
  const finite = (n: unknown) => (typeof n === "number" && Number.isFinite(n) ? n : 0);

  function readMeta() {
    const md = navigator.mediaSession?.metadata;
    let title = md?.title ?? "";
    let artist = md?.artist ?? "";
    let album = md?.album ?? "";
    let cover = "";
    if (md?.artwork?.length) cover = md.artwork[md.artwork.length - 1].src;
    if (!title) title = $(SEL.title)?.textContent?.trim() ?? "";
    if (!artist || !album) {
      // byline: "Artist • Album • Year"
      const parts = ($(SEL.byline)?.textContent ?? "").split("•").map((p) => p.trim());
      if (!artist) artist = parts[0] ?? "";
      if (!album) album = parts[1] ?? "";
    }
    return { title, artist, album, cover };
  }

  function read(): Report {
    const v = video();
    const p = player();
    let volume = finite(p?.getVolume?.());
    if (!volume && v) volume = Math.round(v.volume * 100);
    return {
      videoId: new URLSearchParams(location.search).get("v") ?? "",
      ...readMeta(),
      duration: finite(v?.duration),
      position: finite(v?.currentTime),
      playing: !!v && !v.paused && !v.ended,
      volume,
      like: $(SEL.likeRenderer)?.getAttribute(LIKE_ATTR) ?? "INDIFFERENT",
    };
  }

  // ---------- reporting (only on change) ----------
  let lastKey = "";
  let lastSentPos = -10;
  let lastSentAt = 0;

  function send(force = false) {
    const r = read();
    const { position, ...rest } = r;
    const key = JSON.stringify(rest);
    const now = Date.now();
    const structural = key !== lastKey;
    const posDue = r.playing && now - lastSentAt >= 1000 && Math.abs(position - lastSentPos) >= 1;
    if (!force && !structural && !posDue) return;
    lastKey = key;
    lastSentPos = position;
    lastSentAt = now;
    window.__TAURI_INTERNALS__?.invoke("player_report", { report: r }).catch(() => {});
  }

  let pending = 0;
  function schedule() {
    if (pending) return;
    pending = window.setTimeout(() => {
      pending = 0;
      send();
    }, 120);
  }

  // Media events don't bubble but can be captured on document: no need to find <video> first.
  for (const ev of ["play", "pause", "ended", "loadedmetadata", "durationchange", "volumechange", "seeked"]) {
    document.addEventListener(ev, () => (ev === "seeked" ? send(true) : schedule()), true);
  }
  document.addEventListener("timeupdate", () => send(), true);

  // ---------- targeted observer on the player bar ----------
  function attachObserver() {
    const bar = $(SEL.playerBar);
    if (!bar) return false;
    new MutationObserver(schedule).observe(bar, {
      subtree: true,
      childList: true,
      characterData: true,
      attributes: true,
      attributeFilter: [LIKE_ATTR, "title", "src"],
    });
    schedule();
    return true;
  }
  if (!attachObserver()) {
    // Startup only: wait for the SPA to render the bar, then stop looking.
    const t = window.setInterval(() => {
      if (attachObserver()) clearInterval(t);
    }, 500);
  }

  // ---------- ads / CSS ----------
  const style = document.createElement("style");
  style.id = "__ytmr_style";
  let cfg: Cfg = window.__YTMR_CFG__ ?? { blockAds: false, customCss: "" };

  function configure(c: Cfg) {
    cfg = c;
    style.textContent = (cfg.blockAds ? AD_HIDE_CSS : "") + "\n" + (cfg.customCss ?? "");
    if (!style.isConnected) (document.head ?? document.documentElement).appendChild(style);
  }

  // Skip audio/video ads when the player is in "ad" mode (cheap, only on ad state changes).
  function skipAd() {
    if (!cfg.blockAds) return;
    const root = $(SEL.moviePlayer);
    if (!root?.matches(SEL.adShowing)) return;
    $<HTMLElement>(SEL.skipAdButton)?.click();
    const v = video();
    if (v && Number.isFinite(v.duration) && v.duration > 0) {
      v.muted = true;
      v.currentTime = v.duration;
    }
  }
  document.addEventListener("durationchange", skipAd, true);
  document.addEventListener("playing", skipAd, true);

  // ---------- home page customization ----------
  const invoke = (cmd: string, args?: Record<string, unknown>) =>
    window.__TAURI_INTERNALS__?.invoke(cmd, args) ?? Promise.reject(new Error("no IPC"));
  const home = createHome(invoke, window.__YTMR_HOME__ ?? null);

  // ---------- commands (called by Rust through eval) ----------
  const click = (sel: string) => $<HTMLElement>(sel)?.click();
  const api = {
    play() {
      const v = video();
      if (v?.paused) click(SEL.playPause);
    },
    pause() {
      const v = video();
      if (v && !v.paused) click(SEL.playPause);
    },
    toggle() {
      click(SEL.playPause);
    },
    next() {
      click(SEL.next);
    },
    previous() {
      click(SEL.previous);
    },
    seek(s: number) {
      const v = video();
      if (v && Number.isFinite(s)) v.currentTime = s;
    },
    setVolume(vol: number) {
      const p = player();
      if (p?.setVolume) p.setVolume(vol);
      else {
        const v = video();
        if (v) v.volume = Math.min(1, Math.max(0, vol / 100));
      }
      schedule();
    },
    changeVolume(delta: number) {
      api.setVolume(Math.min(100, Math.max(0, read().volume + delta)));
    },
    like() {
      click(SEL.likeButton);
    },
    dislike() {
      click(SEL.dislikeButton);
    },
    configure,
    home,
    debugHome: home.debugHome,
  };
  window.__ytmr = api;
  Object.defineProperty(window, "__ytmr", { value: api, writable: false, configurable: false });

  configure(cfg);
  // <head> may not exist yet at document-start: re-attach once the DOM is ready.
  document.addEventListener("DOMContentLoaded", () => configure(cfg), { once: true });
}

// At document start even <html> may not exist yet.
if (document.documentElement) main();
else {
  new MutationObserver((_, observer) => {
    if (!document.documentElement) return;
    observer.disconnect();
    main();
  }).observe(document, { childList: true });
}
