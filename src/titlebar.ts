import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

const on = (id: string, cmd: string) =>
  document.getElementById(id)?.addEventListener("click", () => void invoke(cmd));

on("back", "nav_back");
on("forward", "nav_forward");
on("home", "nav_home");
on("settings", "open_settings");
on("mini", "miniplayer_toggle");
on("min", "win_minimize");
on("max", "win_toggle_maximize");
on("close", "win_close");
on("customize", "home_edit_toggle");

// Only offered while the home page is displayed.
const customize = document.getElementById("customize") as HTMLButtonElement;
void listen<boolean>("home-page", (e) => (customize.hidden = !e.payload));

const MAX_ICON = '<svg viewBox="0 0 16 16"><rect x="3" y="3" width="10" height="10"/></svg>';
const RESTORE_ICON = '<svg viewBox="0 0 16 16"><rect x="3" y="5" width="8" height="8"/><path d="M5 5V3h8v8h-2"/></svg>';

async function syncMaxIcon() {
  const max = (await invoke<boolean>("win_is_maximized").catch(() => false)) ?? false;
  const btn = document.getElementById("max");
  if (btn) btn.innerHTML = max ? RESTORE_ICON : MAX_ICON;
}
let t = 0;
window.addEventListener("resize", () => {
  clearTimeout(t);
  t = window.setTimeout(syncMaxIcon, 100);
});
document.querySelector(".drag")?.addEventListener("dblclick", () => void invoke("win_toggle_maximize"));
void syncMaxIcon();

const signin = document.getElementById("signin") as HTMLButtonElement;
const msg = document.getElementById("msg") as HTMLElement;
let hideTimer = 0;
function show(text: string, ok = false, sticky = false) {
  msg.textContent = text;
  msg.className = ok ? "msg ok" : "msg";
  msg.hidden = false;
  clearTimeout(hideTimer);
  if (!sticky) hideTimer = window.setTimeout(() => (msg.hidden = true), 6000);
}

signin.addEventListener("click", () => void invoke("signin_external").catch(() => {}));

void listen<{ state: "running" | "done" | "error"; message: string }>("signin-state", (e) => {
  const { state, message } = e.payload;
  signin.disabled = state === "running";
  show(message, state === "done", state === "running");
});
