import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

interface State {
  title: string;
  artist: string;
  cover: string;
  duration: number;
  position: number;
  playing: boolean;
  like: "like" | "dislike" | "indifferent";
}

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const cmd = (c: string, arg?: number) => void invoke("player_cmd", { cmd: c, arg });

$("prev").onclick = () => cmd("previous");
$("next").onclick = () => cmd("next");
$("play").onclick = () => cmd("toggle");
$("like").onclick = () => cmd("like");
$("close").onclick = () => void invoke("win_close");
$("bar").onclick = (e) => {
  if (st && st.duration > 0) cmd("seek", (e.offsetX / $("bar").clientWidth) * st.duration);
};

const PLAY = "M7 4l13 8-13 8z";
const PAUSE = "M6 4h4v16H6zM14 4h4v16h-4z";

let st: State | null = null;
let base = 0; // performance.now() at the time `st.position` was received
let timer = 0;

function paintProgress() {
  if (!st || st.duration <= 0) return;
  const pos = st.position + (st.playing ? (performance.now() - base) / 1000 : 0);
  $("fill").style.width = `${Math.min(100, (pos / st.duration) * 100)}%`;
}

function render(s: State) {
  st = s;
  base = performance.now();
  $("title").textContent = s.title || "Nothing playing";
  $("artist").textContent = s.artist;
  const cover = $<HTMLImageElement>("cover");
  if (s.cover && cover.src !== s.cover) cover.src = s.cover;
  $("bg").style.backgroundImage = s.cover ? `url("${s.cover}")` : "";
  $("play-icon").firstElementChild!.setAttribute("d", s.playing ? PAUSE : PLAY);
  $("like").classList.toggle("on", s.like === "like");
  clearInterval(timer);
  paintProgress();
  // Progress animation only runs while playing.
  if (s.playing) timer = window.setInterval(paintProgress, 500);
}

void listen<State>("player-state", (e) => render(e.payload));
void invoke<State>("state_get").then(render);
