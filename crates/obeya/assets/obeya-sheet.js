// The head and foot every view in the sheet has: a title, a line under it,
// the close button, and the foot's presses.
import { button, el } from "./obeya-kit.js";

/**
 * @param {string | Node} title @param {string | Node | null} meta @param {() => void} close @param {Node[]} [extra] put before the close button
 */
export function head(title, meta, close, extra) {
  const h = el("div", "obeya-sheet-head"), d = el("div"), h2 = el("h2");
  h2.id = "obeya-sheet-title";
  h2.append(title);
  d.append(h2, el("div", "obeya-sheet-meta"));
  if (meta) /** @type {HTMLElement} */ (d.lastChild).append(meta);
  const x = button("obeya-close", "×", close);
  x.setAttribute("aria-label", "Close");
  h.append(d, ...(extra || []), x);
  return h;
}

/** @param {(string | Node)[]} parts */
export function foot(...parts) {
  const f = el("div", "obeya-sheet-foot");
  f.append(...parts);
  return f;
}
