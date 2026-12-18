import { invoke } from "@tauri-apps/api/core";
import { initHomeTab } from "./settings-home";

type Json = Record<string, any>;
let settings: Json = {};

const $ = <T extends HTMLElement>(s: string) => document.querySelector<T>(s)!;
const get = (path: string) => path.split(".").reduce<any>((o, k) => o?.[k], settings);
function set(path: string, value: unknown) {
  const keys = path.split(".");
  const last = keys.pop()!;
  keys.reduce<any>((o, k) => o[k], settings)[last] = value;
}

let timer = 0;
function scheduleSave() {
  clearTimeout(timer);
  timer = window.setTimeout(async () => {
    try {
      settings = await invoke<Json>("settings_set", { new: settings });
    } catch (e) {
      console.error(e);
    }
  }, 300);
}

/** Electron-style accelerator from a keydown event, e.g. "CommandOrControl+Alt+P". */
function accelerator(e: KeyboardEvent): string | null {
  if (["Control", "Shift", "Alt", "Meta"].includes(e.key)) return null;
  const mods: string[] = [];
  if (e.ctrlKey || e.metaKey) mods.push("CommandOrControl");
  if (e.altKey) mods.push("Alt");
  if (e.shiftKey) mods.push("Shift");
  let key = e.code;
  if (key.startsWith("Key")) key = key.slice(3);
  else if (key.startsWith("Digit")) key = key.slice(5);
  else if (key.startsWith("Arrow")) key = key.slice(5);
  if (!mods.length && !/^F\d+$/.test(key) && !key.startsWith("Media")) return null;
  return [...mods, key].join("+");
}

function bind() {
  document.querySelectorAll<HTMLInputElement | HTMLTextAreaElement>("[data-path]").forEach((el) => {
    const path = el.dataset.path!;
    const v = get(path);
    if (el instanceof HTMLInputElement && el.type === "checkbox") {
      el.checked = !!v;
      el.addEventListener("change", () => {
        set(path, el.checked);
        scheduleSave();
      });
    } else if (el.classList.contains("accel")) {
      el.value = v ?? "";
      el.addEventListener("keydown", (e: Event) => {
        const ke = e as KeyboardEvent;
        e.preventDefault();
        if (ke.key === "Backspace" || ke.key === "Delete") el.value = "";
        else {
          const a = accelerator(ke);
          if (!a) return;
          el.value = a;
        }
        set(path, el.value);
        scheduleSave();
      });
    } else {
      el.value = v ?? "";
      el.addEventListener("input", () => {
        set(path, el instanceof HTMLInputElement && el.type === "number" ? Number(el.value) : el.value);
        scheduleSave();
      });
    }
  });
}

function renderClients() {
  const box = $("#clients");
  box.innerHTML = "";
  for (const c of settings.companion.clients as Json[]) {
    const row = document.createElement("div");
    row.className = "client";
    const name = document.createElement("span");
    name.textContent = `Authorized: ${c.name}`;
    const btn = document.createElement("button");
    btn.className = "btn ghost";
    btn.textContent = "Revoke";
    btn.onclick = () => {
      settings.companion.clients = settings.companion.clients.filter((x: Json) => x.id !== c.id);
      scheduleSave();
      renderClients();
    };
    row.append(name, btn);
    box.append(row);
  }
}

function renderLastfm() {
  const u = settings.lastfm.username as string;
  const ok = !!settings.lastfm.sessionKey;
  $("#lfm-status").textContent = ok ? `Connected as ${u || "?"}` : "Not connected";
  $("#lfm-disconnect").style.display = ok ? "" : "none";
}

async function init() {
  settings = await invoke<Json>("settings_get");
  bind();
  renderClients();
  renderLastfm();

  document.querySelectorAll<HTMLButtonElement>("#nav button").forEach((b) =>
    b.addEventListener("click", () => {
      document.querySelectorAll("#nav button, .tab").forEach((e) => e.classList.remove("active"));
      b.classList.add("active");
      $(`#tab-${b.dataset.tab}`).classList.add("active");
    }),
  );
  void initHomeTab().catch((e) => console.error(e));
  $("#min").onclick = () => void invoke("win_minimize");
  $("#close").onclick = () => void invoke("win_close");

  $("#lfm-connect").onclick = async () => {
    const btn = $("#lfm-connect");
    try {
      await invoke("settings_set", { new: settings });
      await invoke("lastfm_auth_start");
      btn.textContent = "Finish connection";
      btn.onclick = async () => {
        try {
          settings = await invoke<Json>("lastfm_auth_finish");
          btn.textContent = "Connect";
          renderLastfm();
        } catch (e) {
          $("#lfm-status").textContent = `Error: ${e}`;
        }
      };
      $("#lfm-status").textContent = "Authorize in your browser, then click “Finish connection”";
    } catch (e) {
      $("#lfm-status").textContent = `Error: ${e}`;
    }
  };
  $("#lfm-disconnect").onclick = () => {
    settings.lastfm.sessionKey = "";
    settings.lastfm.username = "";
    scheduleSave();
    renderLastfm();
  };

  $("#signin").onclick = async () => {
    const btn = $<HTMLButtonElement>("#signin");
    btn.disabled = true;
    $("#signin-status").textContent = "A browser window opened: sign in there. It closes by itself when done.";
    try {
      const n = await invoke<number>("signin_external");
      $("#signin-status").textContent = `Signed in (${n} cookies imported).`;
    } catch (e) {
      $("#signin-status").textContent = `Error: ${e}`;
    } finally {
      btn.disabled = false;
    }
  };

  const info = await invoke<{ name: string; version: string }>("app_info");
  $("#about").textContent = `${info.name} v${info.version}`;
}
void init();
