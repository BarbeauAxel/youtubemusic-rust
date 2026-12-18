// Small DOM helpers. Text always goes through textContent: never innerHTML.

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

export const UI_CSS = `
:host { font-family: "Roboto", "Segoe UI", sans-serif; color: #fff; }
button { font: inherit; color: #fff; background: #3a3a3a; border: 0; border-radius: 6px; min-width: 30px; height: 30px; padding: 0 8px; cursor: pointer; }
button:hover { background: #555; }
button:focus-visible, input:focus-visible { outline: 2px solid #f44336; }
button.primary { background: #f44336; }
input { font: inherit; color: #fff; background: #111; border: 1px solid #555; border-radius: 6px; height: 28px; padding: 0 8px; }
`;

let toastTimer = 0;
export function toast(message: string) {
  document.querySelector(".ytmr-toast")?.remove();
  const [host, root] = shadowHost(
    "ytmr-toast",
    `div { position: fixed; left: 50%; bottom: 190px; transform: translateX(-50%); z-index: 3000; background: #212121; border: 1px solid #f44336; border-radius: 8px; padding: 10px 16px; font: 14px "Segoe UI", sans-serif; color: #fff; }`,
  );
  root.append(el("div", { text: message }));
  document.documentElement.append(host);
  clearTimeout(toastTimer);
  toastTimer = window.setTimeout(() => host.remove(), 4000);
}
