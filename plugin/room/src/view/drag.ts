// Drag and the held press on the board (U1), the prototype's holdToDrag
// (index.html 4838 to 4985). A press held for a second wiggles the ticket
// or the epic and then lifts it, and only then does it follow the pointer.
// A press let go or moved more than SLOP before that is a press or a
// scroll, never a move. Letting go drops it where the board shows; Escape,
// a cancelled or lost pointer, a mouse let go outside the window or a new
// drawing of the board puts it back. A completed hold is not also a click.
// HTML5 drag and drop is not used: a browser starts its own drag after a
// few pixels, before the hold is done. Pointer handling stays imperative
// listeners, as the prototype's; what a drop means is the board's
// (board.ts), handed in as a Mover.
import type { ViewCtx } from "./types.js";
import { createRoot } from "./solid.js";

/** The hold, the slop a hand may wander in it, and the edge that scrolls, as the prototype's. */
export const HOLD = 1000;
export const SLOP = 10;
export const EDGE = 48;
const WIGGLE: Keyframe[] = [{ transform: "rotate(0)" }, { transform: "rotate(-1.6deg)" }, { transform: "rotate(1.6deg)" }, { transform: "rotate(0)" }];

/** What a held ticket or epic does when it lifts, is moved, is let go and ends. */
export interface Mover {
  lift(): void;
  over(x: number, y: number): void;
  drop(): void;
  end(): void;
}

/** The one hold or drag going on, whatever the pointer: one at a time. */
let holding: { node: HTMLElement; end: (drop: boolean) => void } | null = null;

/** Ends a hold or a drag whose card or epic a new drawing of the board took away. */
export function settleDrag(): void {
  if (holding && !holding.node.isConnected) holding.end(false);
}

/** Ends any hold or drag going on, put back: the board is closing. */
export function endHold(): void {
  holding?.end(false);
}

const eatClick = (e: Event): void => {
  e.preventDefault();
  e.stopPropagation();
};

// A completed or put back hold is not a click. A browser may send that
// click a task later, as a touch's is, so it is swallowed until it comes
// or the next press or key does.
const swallowing = new WeakMap<Window, () => void>();
function swallowClick(w: Window): void {
  swallowing.get(w)?.();
  const eatOnce = (e: Event): void => {
    unswallow();
    eatClick(e);
  };
  const unswallow = (): void => {
    w.removeEventListener("click", eatOnce, true);
    w.removeEventListener("pointerdown", unswallow, true);
    w.removeEventListener("keydown", unswallow, true);
    if (swallowing.get(w) === unswallow) swallowing.delete(w);
  };
  swallowing.set(w, unswallow);
  w.addEventListener("click", eatOnce, true);
  w.addEventListener("pointerdown", unswallow, true);
  w.addEventListener("keydown", unswallow, true);
}

/** The nearest part of the board under the point that scrolls: a column's list or, on a phone, the board's body. */
function scrollerAt(w: Window, at: Element | null): Element | null {
  for (let e = at; e && !e.matches("dialog"); e = e.parentElement) {
    if (e.scrollHeight > e.clientHeight + 1 && /auto|scroll/.test(w.getComputedStyle(e).overflowY)) return e;
  }
  return null;
}

type PointerLike = MouseEvent & { pointerId?: number; pointerType?: string; isPrimary?: boolean };

/**
 * Makes `node` lift after a held press whose target `own` says is its
 * own, and hands what follows to `on`.
 * @param {HTMLElement} node @param {(t: Element) => boolean} own @param {Mover} on
 */
export function holdToDrag(node: HTMLElement, own: (t: Element) => boolean, on: Mover): void {
  // The page's window, read at the press: a node the html template made
  // belongs to the template's own document, which has no window, until
  // the board puts it on the page.
  let d = node.ownerDocument;
  let w = d.defaultView as Window;
  let timer: ReturnType<typeof setTimeout> | 0 = 0;
  let wig: { cancel(): void } | null = null;
  let armed = false;
  let id: number | undefined;
  let kind = "";
  let x0 = 0;
  let y0 = 0;
  let x = 0;
  let y = 0;
  let ghost: HTMLElement | null = null;
  let roll = 0;
  const still = (): boolean => !!w?.matchMedia?.("(prefers-reduced-motion: reduce)")?.matches;
  const stop = (): void => {
    if (timer) clearTimeout(timer);
    timer = 0;
    if (wig) {
      wig.cancel();
      wig = null;
    }
  };
  const end = (drop: boolean): void => {
    stop();
    for (const [t, f] of hear) w.removeEventListener(t, f, true);
    if (holding === me) holding = null;
    node.classList.remove("obeya-holding", "obeya-armed", "obeya-dragging");
    if (!armed) return;
    armed = false;
    if (roll) w.cancelAnimationFrame(roll);
    roll = 0;
    if (ghost) {
      ghost.remove();
      ghost = null;
    }
    try {
      if (id !== undefined && node.hasPointerCapture?.(id)) node.releasePointerCapture(id);
    } catch {
      /* already let go */
    }
    swallowClick(w);
    if (drop && node.isConnected) on.drop();
    on.end();
  };
  const me = { node, end };
  const lift = (): void => {
    timer = 0;
    if (!node.isConnected) return end(false);
    stop();
    armed = true;
    node.classList.remove("obeya-holding");
    node.classList.add("obeya-armed");
    try {
      if (id !== undefined) node.setPointerCapture(id);
    } catch {
      /* a pointer already gone ends on its own */
    }
    on.lift();
  };
  // A light copy follows the pointer; the card stays in place, faded.
  const follow = (): void => {
    if (!ghost) {
      const r = node.getBoundingClientRect();
      const copy = node.cloneNode(true) as HTMLElement;
      // A copied <select> shows its first choice, not the one chosen.
      const sels = node.querySelectorAll("select");
      copy.querySelectorAll("select").forEach((s, i) => {
        const from = sels[i];
        if (from) s.value = from.value;
      });
      copy.classList.remove("obeya-armed", "obeya-found");
      copy.classList.add("obeya-ghost");
      copy.inert = true;
      copy.setAttribute("aria-hidden", "true");
      Object.assign(copy.style, { left: r.left + "px", top: r.top + "px", width: r.width + "px" });
      (node.closest("dialog") || d.body).append(copy);
      ghost = copy;
      // A dialog may place fixed things from its own corner.
      const g = copy.getBoundingClientRect();
      x0 -= r.left - g.left;
      y0 -= r.top - g.top;
      node.classList.add("obeya-dragging");
    }
    ghost.style.transform = "translate(" + (x - x0) + "px, " + (y - y0) + "px)";
    on.over(x, y);
  };
  const scroll = (): void => {
    roll = 0;
    const s = armed ? scrollerAt(w, d.elementFromPoint?.(x, y) || null) : null;
    if (!s) return;
    const r = s.getBoundingClientRect();
    const by = y < r.top + EDGE ? y - r.top - EDGE : y > r.bottom - EDGE ? y - r.bottom + EDGE : 0;
    if (!by) return;
    s.scrollTop += Math.sign(by) * Math.ceil(Math.min(Math.abs(by), EDGE) / 3);
    on.over(x, y);
    roll = w.requestAnimationFrame(scroll);
  };
  const hear: [string, (e: Event) => void][] = [
    [
      "pointermove",
      (ev) => {
        const e = ev as PointerLike;
        if (e.pointerId !== id) return;
        // A mouse let go outside the window comes back with no button down.
        if (!node.isConnected || (e.pointerType === "mouse" && !e.buttons)) return end(false);
        x = e.clientX;
        y = e.clientY;
        if (timer) {
          if (Math.hypot(x - x0, y - y0) > SLOP) end(false);
          return;
        }
        if (!armed) return;
        follow();
        if (!roll) roll = w.requestAnimationFrame(scroll);
      },
    ],
    ["pointerup", (e) => (e as PointerLike).pointerId === id && end(true)],
    ["pointercancel", (e) => (e as PointerLike).pointerId === id && end(false)],
    ["lostpointercapture", (e) => (e as PointerLike).pointerId === id && e.target === node && end(false)],
    ["blur", (e) => e.target === w && end(false)],
    [
      "keydown",
      (e) => {
        if ((e as KeyboardEvent).key !== "Escape") return;
        if (armed) {
          e.preventDefault();
          e.stopImmediatePropagation();
        }
        end(false);
      },
    ],
  ];
  node.addEventListener("pointerdown", (ev) => {
    const e = ev as PointerLike;
    const t = e.target as Element | null;
    // A Ctrl-press is a Mac's menu click, never a hold.
    if (e.button !== 0 || e.ctrlKey || e.isPrimary === false || !t || !own(t) || t.closest(".obeya-bc-ctl, select")) return;
    if (holding && holding !== me && holding.node.isConnected) return;
    const here = node.ownerDocument.defaultView;
    if (!here) return;
    holding?.end(false);
    holding = me;
    d = node.ownerDocument;
    w = here;
    id = e.pointerId;
    kind = e.pointerType ?? "";
    x0 = x = e.clientX;
    y0 = y = e.clientY;
    for (const [type, f] of hear) w.addEventListener(type, f, true);
    node.classList.add("obeya-holding");
    if (!still() && typeof node.animate === "function") {
      wig = node.animate(WIGGLE, { duration: 240, iterations: Infinity, easing: "ease-in-out", delay: 150 });
    }
    timer = setTimeout(lift, HOLD);
  });
  // Held, a touch moves the card, not the page, and a long press is not a
  // menu; a mouse's menu stays the person's.
  node.addEventListener(
    "touchmove",
    (e) => {
      if (armed) e.preventDefault();
    },
    { passive: false },
  );
  node.addEventListener("contextmenu", (e) => {
    if (armed || (timer && kind !== "mouse")) e.preventDefault();
  });
}

/** One unit of a column as a drop reads it: its key and its open tickets. */
export interface SpotUnit {
  key: string;
  ns: number[];
}

/**
 * Whether the unit `key`, let go in a column whose open units are `units`
 * before the unit `before` (null for the end), is let go where it already
 * is: no move, and no word of one.
 * @param {SpotUnit[]} units @param {string} key @param {string | null} before
 */
export function inPlace(units: SpotUnit[], key: string, before: string | null): boolean {
  const i = units.findIndex((u) => u.key === key);
  return i >= 0 && (before == null ? units.length : units.findIndex((u) => u.key === before)) === i + 1;
}

/** Where a lifted ticket or epic would land: the column and the unit it goes before (null for the end). */
export interface Aim {
  ri: number;
  before: string | null;
}

/** What aimAt asks the board of the unit lifted. */
export interface AimAsk {
  /** The key of the unit a ticket's card belongs to. */
  keyOf(n: number): string | null;
  /** Whether column `ri` refuses the lifted unit (an epic over current, D8). */
  refuses(ri: number): boolean;
}

/** Takes away every drop line and every why the board shows. @param {ParentNode} sheet */
export function clearDrop(sheet: ParentNode): void {
  for (const c of sheet.querySelectorAll(".obeya-drop-before, .obeya-drop-end")) c.classList.remove("obeya-drop-before", "obeya-drop-end");
  for (const why of sheet.querySelectorAll<HTMLElement>(".obeya-board-why")) why.hidden = true;
}

/**
 * Where the unit `key` would land at the point, shown on the board: the
 * drop line before the unit under the pointer's half, or at the list's
 * end; never on the lifted unit itself. A column that refuses it shows no
 * place to land and says why. Whole units only: a drop lands before a
 * ticket on its own or before an epic's frame.
 * @param {HTMLElement} sheet @param {number} x @param {number} y @param {string} key @param {AimAsk} ask
 */
export function aimAt(sheet: HTMLElement, x: number, y: number, key: string, ask: AimAsk): Aim | null {
  clearDrop(sheet);
  const hit = sheet.ownerDocument.elementFromPoint?.(x, y) ?? null;
  const list = hit?.closest<HTMLElement>(".obeya-board-list") ?? null;
  if (!list || !sheet.contains(list)) return null;
  const ri = Number(list.dataset.obeyaRi);
  if (ask.refuses(ri)) {
    const why = list.parentElement?.querySelector<HTMLElement>(".obeya-board-why");
    if (why) why.hidden = false;
    return null;
  }
  const unitOf = (c: Element): string | null => {
    const n = (c as HTMLElement).dataset.obeyaN ?? c.querySelector<HTMLElement>(".obeya-board-card")?.dataset.obeyaN;
    return n === undefined ? null : ask.keyOf(Number(n));
  };
  const spots = [...list.children].filter(
    (c) => (c.matches(".obeya-board-card:not(.obeya-done)") || c.matches(".obeya-board-group")) && unitOf(c) !== key,
  ) as HTMLElement[];
  const at = spots.findIndex((c) => y < c.getBoundingClientRect().top + c.offsetHeight / 2);
  const target = at < 0 ? null : (spots[at] ?? null);
  if (target) target.classList.add("obeya-drop-before");
  else list.classList.add("obeya-drop-end");
  return { ri, before: target ? unitOf(target) : null };
}

export function mountDrag(ctx: ViewCtx): void {
  // A Solid root of its own (AGENTS.md). The hold has no drawing of its
  // own: the board hands each card and epic to holdToDrag as it draws
  // them. A page that goes away ends any hold.
  createRoot(() => {
    ctx.document.defaultView?.addEventListener("pagehide", () => endHold());
  });
}
