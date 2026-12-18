// Small DOM helpers. Text always goes through textContent: never innerHTML.

import { icon, type Icon } from "./icons";

export function el<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  props: { class?: string; text?: string; title?: string } = {},
  ...children: Node[]
): HTMLElementTagNameMap[K] {
  const n = document.createElement(tag);
  if (props.class) n.className = props.class;
  if (props.text !== undefined) n.textContent = props.text;
  if (props.title) {
    n.title = props.title;
    n.setAttribute("aria-label", props.title);
  }
  n.append(...children);
  return n;
}

/** A host element whose content is isolated from YouTube's CSS (and the other way round). */
export function shadowHost(className: string, css: string): [HTMLDivElement, ShadowRoot] {
  const host = el("div", { class: className });
  const root = host.attachShadow({ mode: "open" });
  root.append(el("style", { text: css }));
  return [host, root];
}

export function button(label: string, title: string, onClick: () => void, cls = ""): HTMLButtonElement {
  const b = el("button", { text: label, title, class: cls });
  b.type = "button";
  b.addEventListener("click", (e) => {
    e.preventDefault();
    e.stopPropagation();
    onClick();
  });
  return b;
}

export function iconButton(name: Icon, title: string, onClick: () => void): HTMLButtonElement {
  const b = button("", title, onClick, "icon");
  b.append(icon(name));
  return b;
}

export const UI_CSS = `
:host { font-family: "Roboto", "Segoe UI", sans-serif; color: #fff; }
button { font: 500 14px/1 "Roboto", "Segoe UI", sans-serif; color: #fff; background: rgba(255,255,255,.1); border: 0; border-radius: 18px; min-width: 36px; height: 36px; padding: 0 16px; cursor: pointer; display: inline-flex; align-items: center; justify-content: center; gap: 6px; white-space: nowrap; }
button:hover { background: rgba(255,255,255,.2); }
button.icon { width: 36px; padding: 0; border-radius: 50%; }
button:focus-visible, input:focus-visible { outline: 2px solid #fff; }
button.primary { background: #fff; color: #030303; }
button.primary:hover { background: #ddd; }
input { font: inherit; color: #fff; background: #111; border: 1px solid rgba(255,255,255,.2); border-radius: 18px; height: 36px; padding: 0 14px; }
`;

let toastTimer = 0;
export function toast(message: string) {
  document.querySelector(".ytmr-toast")?.remove();
  const [host, root] = shadowHost(
    "ytmr-toast",
    `div { position: fixed; left: 50%; top: 76px; transform: translateX(-50%); z-index: 3000; background: #212121; border: 1px solid rgba(255,255,255,.15); border-radius: 8px; padding: 10px 16px; font: 14px "Segoe UI", sans-serif; color: #fff; }`,
  );
  root.append(el("div", { text: message }));
  document.documentElement.append(host);
  clearTimeout(toastTimer);
  toastTimer = window.setTimeout(() => host.remove(), 4000);
}
