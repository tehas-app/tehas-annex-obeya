// Prioritize: the whole Milestones view opens at a ticket, whose card is
// scrolled to the middle of its column, outlined and wiggled, so it is
// quick to find; or at an epic, whose group is unfolded and found so. The page opens the view with its address (obeya-page.js
// hears "obeya-prioritize:open"); this finds the card once it is drawn.

/** The press's icon: up and down. Trusted constant. */
export const PRIO = '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M5 13V3M5 3 2.5 5.5M5 3l2.5 2.5M11 3v10M11 13l-2.5-2.5M11 13l2.5-2.5" stroke="currentColor" stroke-width="1.5" fill="none" stroke-linecap="round" stroke-linejoin="round"/></svg>';

/** How long the card stays outlined, and how long the board may take to show it, in ms. */
const OUTLINE = 3200, FIND = 8000;
const WIGGLE = [
  { transform: "rotate(0)" }, { transform: "rotate(-2.5deg)" }, { transform: "rotate(2.5deg)" },
  { transform: "rotate(-2deg)" }, { transform: "rotate(2deg)" }, { transform: "rotate(-1deg)" }, { transform: "rotate(0)" },
];

/** Opens Milestones at ticket `n`, or at epic `n`. @param {number} n @param {boolean} [epic] */
export function prioritize(n, epic = false) {
  const d = document;
  /** @param {string} verb @param {any} detail */
  const emit = (verb, detail) => d.dispatchEvent(new CustomEvent("obeya-prioritize:" + verb, { detail }));
  emit("open", { n });
  const still = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  const start = performance.now();
  /** @type {HTMLElement | null} */
  let found = null, at = 0;
  // The board may be drawn again while the outline shows: the card it
  // draws then is found and outlined in turn.
  const look = () => {
    const sheet = /** @type {HTMLDialogElement | null} */ (d.getElementById("obeya-sheet"));
    const board = d.querySelector("obeya-board");
    const drawn = sheet && sheet.open && board && board.getAttribute("aria-busy") !== "true" ? board : null;
    const card = !drawn ? null : epic
      ? /** @type {HTMLElement | null} */ (drawn.querySelector('details.obeya-bg[data-obeya-epic="' + n + '"]')?.closest(".obeya-board-group") || null)
      : /** @type {HTMLElement | null} */ (drawn.querySelector('.obeya-board-card[data-obeya-n="' + n + '"]'));
    const now = performance.now();
    if (card && card !== found) {
      const first = !found;
      found = card;
      if (first) at = now;
      const fold = /** @type {HTMLDetailsElement | null} */ (epic ? card.querySelector("details.obeya-bg") : card.closest("details.obeya-bg"));
      if (fold && !fold.open) fold.open = true;
      card.scrollIntoView({ block: "center", inline: "nearest", behavior: still || !first ? "auto" : "smooth" });
      card.classList.add("obeya-found");
      const title = /** @type {HTMLElement | null} */ (card.querySelector(epic ? "summary" : ".obeya-bc-title"));
      if (title) title.focus({ preventScroll: true });
      if (first && !still) window.setTimeout(() => found && found.animate(WIGGLE, { duration: 650, iterations: 2, easing: "ease-in-out" }), 350);
    }
    if (found ? now - at < OUTLINE : now - start < FIND) requestAnimationFrame(look);
    else if (found) found.classList.remove("obeya-found");
  };
  requestAnimationFrame(look);
}
