import { invoke } from "@tauri-apps/api/core";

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
