// The page's columns on a wide screen: the handles that resize the side and
// the logbook, and the logbook put away and brought back. The widths and
// whether the logbook is put away are this browser's own, kept in it.
// Loaded once the first view is drawn. No library.

/** Where the choice to put the logbook away is kept; obeya-page.js reads it. */
const HIDDEN = "obeya-log-hidden";
/** The logbook's margins, outside the width of its box. */
const LOG_EDGE = 36;
/** What the chat keeps at least, beside the side and the logbook. */
const CHAT_MIN = 480;

/**
 * A column's width: what was asked, within its bounds and the room the
 * page leaves. Pure.
 * @param {number} want @param {number} min @param {number} max @param {number} room
 */
export const width = (want, min, max, room) => Math.round(Math.max(min, Math.min(max, room, want)));

/**
 * The keyframes that fold a box into another: moved and scaled onto it,
 * its corners rounded to a circle there. Pure.
 * @param {{ left: number, top: number, width: number, height: number }} box
 * @param {{ left: number, top: number, width: number, height: number }} to
 */
export const fold = (box, to) => [
  { transform: "translate(0, 0) scale(1, 1)", borderRadius: "26px" },
  { transform: "translate(" + (to.left - box.left) + "px, " + (to.top - box.top) + "px) scale(" + to.width / box.width + ", " + to.height / box.height + ")",
    borderRadius: (Math.max(to.width, to.height) / 2) * (box.width / to.width) + "px" },
];

/**
 * Puts the logbook away or brings it back. Put away, the column folds into
 * the press in the chat's corner that brings it back, while the chat widens
 * slowly; brought back, the chat narrows to make room. The theme turns CSS
 * transitions off, so this runs on the Web Animations API, and not at all
 * where motion is reduced or the screen is too narrow for the column.
 * @param {any} P the page (obeya-page.js) @param {boolean} hide
 */
export function hideLog(P, hide) {
  const w = /** @type {Window & typeof globalThis} */ (P.w), d = /** @type {Document} */ (P.d);
  const page = /** @type {HTMLElement} */ (d.querySelector(".obeya-page")), log = /** @type {HTMLElement} */ (d.getElementById("obeya-log"));
  const from = page.classList.contains("obeya-has-log") ? log.getBoundingClientRect() : null;
  const still = w.matchMedia("(prefers-reduced-motion: reduce)").matches || w.innerWidth < 1200;
  const track = () => w.getComputedStyle(page).getPropertyValue("--log-track").trim() || "0px";
  // The column as it is now, drawn again outside it to fold away.
  /** @type {HTMLElement | null} */
  let ghost = null;
  if (hide && from && from.width && !still) {
    ghost = d.createElement("div");
    ghost.className = "obeya-log-ghost";
    ghost.append(...[...log.children].map((c) => c.cloneNode(true)));
  }
  const before = track();
  try { if (hide) w.localStorage.setItem(HIDDEN, "1"); else w.localStorage.removeItem(HIDDEN); } catch (_) { /* kept for this page only */ }
  P.set({ logHidden: hide });
  if (still) return;
  const ease = "cubic-bezier(.4, 0, .2, 1)", ms = hide ? 900 : 650;
  const after = track();
  if (before !== after) {
    const wide = parseFloat(page.style.getPropertyValue("--log-w")) || Math.max(300, Math.min(440, w.innerWidth * 0.26));
    page.style.setProperty("--log-final", wide - LOG_EDGE + "px");
    page.classList.add("obeya-log-moving");
    for (const a of page.getAnimations()) a.cancel();
    page.animate([{ "--log-track": before }, { "--log-track": after }], { duration: ms, easing: ease })
      .finished.then(() => page.classList.remove("obeya-log-moving"), () => {});
    const chat = /** @type {HTMLElement} */ (page.querySelector(".obeya-chat"));
    chat.animate([{ marginRight: hide ? "0px" : "24px" }, { marginRight: hide ? "24px" : "0px" }], { duration: ms, easing: ease });
  }
  const btn = /** @type {HTMLElement | null} */ (d.querySelector(".obeya-log-show"));
  if (!ghost || !from || !btn) return;
  const g = ghost;
  g.setAttribute("aria-hidden", "true");
  g.inert = true;
  Object.assign(g.style, { display: "flex", position: "fixed", left: from.left + "px", top: from.top + "px", width: from.width + "px", height: from.height + "px",
    margin: "0", zIndex: "20", transformOrigin: "0 0", pointerEvents: "none" });
  d.body.append(g);
  g.animate(fold(from, btn.getBoundingClientRect()), { duration: 650, easing: "cubic-bezier(.55, 0, .7, .2)", fill: "forwards" })
    .finished.then(() => g.remove(), () => g.remove());
  btn.animate([{ transform: "scale(.6)" }, { transform: "scale(1.25)", offset: 0.7 }, { transform: "scale(1)" }], { duration: 280, delay: 590, easing: "ease-out", fill: "backwards" });
}

/**
 * The handles between the columns: drag, or focus and use the arrow keys
 * (Shift for a bigger step); a double click puts the column back to its
 * width. The logbook's handle dragged far to the right puts it away.
 * @param {any} P the page (obeya-page.js) @returns {() => void} what stops them
 */
export function columns(P) {
  const w = /** @type {Window & typeof globalThis} */ (P.w), d = /** @type {Document} */ (P.d);
  const page = /** @type {HTMLElement | null} */ (d.querySelector(".obeya-page"));
  const $ = (/** @type {string} */ id) => /** @type {HTMLElement | null} */ (d.getElementById(id));
  /** @typedef {{ handle: HTMLElement, prop: string, min: number, max: number, now: () => number, at: (x: number, box: DOMRect) => number, grow: Record<string, number> }} Side */
  /** @type {Side[]} */
  const sides = [];
  const side = $("obeya-grip-side"), log = $("obeya-grip-log");
  if (!page) return () => {};
  if (side) sides.push({ handle: side, prop: "--side-w", min: 220, max: 480, grow: { ArrowRight: 1, ArrowLeft: -1 },
    now: () => (/** @type {HTMLElement} */ ($("obeya-side"))).getBoundingClientRect().width, at: (x, box) => x - box.left });
  if (log) sides.push({ handle: log, prop: "--log-w", min: 280, max: 760, grow: { ArrowLeft: 1, ArrowRight: -1 },
    now: () => (/** @type {HTMLElement} */ ($("obeya-log"))).getBoundingClientRect().width + LOG_EDGE, at: (x, box) => box.right - x });
  const key = (/** @type {Side} */ s) => "obeya-col-" + s.prop;
  /** @param {Side} s @param {number} want @param {boolean} keep */
  const set = (s, want, keep) => {
    const v = width(want, s.min, s.max, page.getBoundingClientRect().width - CHAT_MIN);
    page.style.setProperty(s.prop, v + "px");
    s.handle.setAttribute("aria-valuenow", String(v));
    if (keep) try { w.localStorage.setItem(key(s), String(v)); } catch (_) { /* kept for this page only */ }
  };
  /** @type {(() => void)[]} */
  const offs = [];
  /** @param {EventTarget} t @param {string} type @param {(e: any) => void} fn */
  const on = (t, type, fn) => { t.addEventListener(type, fn); offs.push(() => t.removeEventListener(type, fn)); };
  for (const s of sides) {
    s.handle.setAttribute("aria-valuemin", String(s.min));
    s.handle.setAttribute("aria-valuemax", String(s.max));
    try { const v = Number(w.localStorage.getItem(key(s))); if (v) page.style.setProperty(s.prop, v + "px"); } catch (_) { /* the default width */ }
    // No text is selected while a handle is dragged.
    on(s.handle, "mousedown", (e) => e.preventDefault());
    on(s.handle, "pointerdown", (/** @type {PointerEvent} */ e) => {
      e.preventDefault();
      w.getSelection()?.removeAllRanges();
      s.handle.setPointerCapture(e.pointerId);
      s.handle.classList.add("obeya-dragging");
      d.body.classList.add("obeya-resizing");
      let done = false;
      const up = () => {
        if (done) return;
        done = true;
        s.handle.removeEventListener("pointermove", move);
        s.handle.classList.remove("obeya-dragging");
        d.body.classList.remove("obeya-resizing");
        if (s.prop !== "--log-w" || !P.S().logHidden) set(s, s.now(), true);
      };
      const move = (/** @type {PointerEvent} */ m) => {
        const want = s.at(m.clientX, page.getBoundingClientRect());
        if (s.prop === "--log-w" && want < s.min - 80) { up(); page.style.removeProperty(s.prop); hideLog(P, true); return; }
        set(s, want, false);
      };
      s.handle.addEventListener("pointermove", move);
      s.handle.addEventListener("pointerup", up, { once: true });
      s.handle.addEventListener("pointercancel", up, { once: true });
    });
    on(s.handle, "keydown", (/** @type {KeyboardEvent} */ e) => {
      if (!(e.key in s.grow)) return;
      e.preventDefault();
      set(s, s.now() + s.grow[e.key] * (e.shiftKey ? 64 : 16), true);
    });
    on(s.handle, "dblclick", () => {
      page.style.removeProperty(s.prop);
      s.handle.removeAttribute("aria-valuenow");
      try { w.localStorage.removeItem(key(s)); } catch (_) { /* nothing kept */ }
    });
  }
  return () => { for (const off of offs) off(); };
}
