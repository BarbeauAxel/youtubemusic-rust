import { invoke } from "@tauri-apps/api/core";

const $ = (id: string) => document.getElementById(id)!;

async function done(allow: boolean) {
  await invoke("companion_resolve", { allow });
  await invoke("win_close");
}

$("allow").onclick = () => void done(true);
$("deny").onclick = () => void done(false);

void invoke<{ appName: string; code: string } | null>("companion_pending").then((p) => {
  if (!p) return void invoke("win_close");
  $("who").textContent = p.appName; // textContent: the name comes from a local client, never as HTML
  $("code").textContent = p.code;
});

window.addEventListener("keydown", (e) => {
  if (e.key === "Escape") void done(false);
});
