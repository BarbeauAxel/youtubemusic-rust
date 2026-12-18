// iPhone-like drag: the block lifts and follows the pointer, its neighbours slide aside, then it
// settles. Only inline transforms are used: no node is moved, shared by the page and the settings.

const EASE = "transform .22s cubic-bezier(.2,.8,.2,1)";
const SETTLE_MS = 220;

export interface Drag {
  down: PointerEvent;
  node: HTMLElement;
  /** Siblings in visual order, `node` included. */
  items: HTMLElement[];
  axis: "x" | "y";
  /** Vertically scrolling container, scrolled when the pointer nears its edges. */
  scroller: Element | null;
  /** Saves the new position. The preview stays in place until the returned promise settles. */
  drop(target: HTMLElement, after: boolean): unknown;
  end?(): void;
}

let busy = false;

export function drag({ down, node, items, axis, scroller, drop, end }: Drag) {
  const from = items.indexOf(node);
  if (busy || from < 0) return end?.();
  busy = true;
  const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const transition = still ? "none" : EASE;
  const rects = items.map((n) => n.getBoundingClientRect());
  const start = (i: number) => (axis === "y" ? rects[i].top : rects[i].left);
  const stop = (i: number) => (axis === "y" ? rects[i].bottom : rects[i].right);
  const gap = items.length > 1 ? Math.max(0, start(1) - stop(0)) : 0;
  const shift = stop(from) - start(from) + gap;
  const scroll0 = scroller?.scrollTop ?? 0;
  let pointer = { x: down.clientX, y: down.clientY };
  let lifted = false;
  let to = from;
  let frame = 0;

  const place = (n: HTMLElement, offset: number, extra = "") => {
    n.style.transform = offset || extra ? `translate${axis === "y" ? "Y" : "X"}(${offset}px) ${extra}` : "";
  };

  const update = () => {
    const dx = pointer.x - down.clientX;
    const dy = pointer.y - down.clientY + (scroller?.scrollTop ?? 0) - scroll0;
    const d = axis === "y" ? dy : dx;
    // A neighbour gives way once the leading edge passes its middle.
    to = from;
    for (let j = from + 1; j < items.length; j++) if (stop(from) + d > (start(j) + stop(j)) / 2) to = j;
    for (let j = from - 1; j >= 0; j--) if (start(from) + d < (start(j) + stop(j)) / 2) to = j;
    items.forEach((n, j) => {
      if (j !== from) place(n, from < j && j <= to ? -shift : to <= j && j < from ? shift : 0);
    });
    // Wide blocks shrink a little instead of growing: no horizontal overflow.
    const scale = rects[from].width > 500 ? 0.97 : 1.08;
    node.style.transform = `translate(${axis === "y" ? 0 : dx}px, ${axis === "y" ? dy : 0}px) scale(${scale})`;
  };

  const autoscroll = () => {
    if (scroller && axis === "y") {
      const speed = pointer.y < 120 ? -12 : pointer.y > innerHeight - 140 ? 12 : 0;
      if (speed) {
        scroller.scrollTop += speed;
        update();
      }
    }
    frame = requestAnimationFrame(autoscroll);
  };

  const onMove = (e: PointerEvent) => {
    pointer = { x: e.clientX, y: e.clientY };
    if (!lifted) {
      if (Math.hypot(e.clientX - down.clientX, e.clientY - down.clientY) < 6) return;
      lifted = true;
      node.setAttribute("data-ytmr-dragging", "");
      for (const n of items) n.style.transition = n === node ? "none" : transition;
      frame = requestAnimationFrame(autoscroll);
    }
    update();
  };

  const reset = () => {
    for (const n of items) n.style.transition = n.style.transform = "";
    node.removeAttribute("data-ytmr-dragging");
    busy = false;
  };

  const finish = (commit: boolean) => {
    node.removeEventListener("pointermove", onMove);
    node.removeEventListener("pointerup", onUp);
    node.removeEventListener("pointercancel", onCancel);
    removeEventListener("keydown", onKey, true);
    cancelAnimationFrame(frame);
    if (!lifted) {
      busy = false;
      return end?.();
    }
    if (!commit) to = from;
    // Glide into the free slot, then let the saved order take over.
    node.style.transition = transition;
    place(node, to > from ? stop(to) - stop(from) : start(to) - start(from));
    if (to === from) items.forEach((n) => n !== node && place(n, 0));
    setTimeout(
      async () => {
        end?.();
        try {
          if (to !== from) await drop(items[to], to > from);
        } finally {
          for (const n of items) n.style.transition = "none";
          reset();
        }
      },
      still ? 0 : SETTLE_MS,
    );
  };
  const onUp = () => finish(true);
  const onCancel = () => finish(false);
  const onKey = (e: KeyboardEvent) => {
    if (e.key === "Escape") {
      e.stopImmediatePropagation();
      finish(false);
    }
  };
  node.setPointerCapture(down.pointerId);
  node.addEventListener("pointermove", onMove);
  node.addEventListener("pointerup", onUp);
  node.addEventListener("pointercancel", onCancel);
  addEventListener("keydown", onKey, true);
}
