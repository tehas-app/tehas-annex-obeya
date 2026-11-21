// The session of the work on a ticket: the console of what the factory's
// agent does, in a dialog, read a piece at a time through industry. It
// opens on the latest piece and follows the end while the work runs, until
// the person scrolls up. Text only: it is never read as markup. Loaded on
// first use.
import { DOWN } from "./obeya-text.js";

/** How often a live session is read again, in ms. */
const EVERY = 2000;
/** The most text kept in the dialog; older lines go first. */
const KEEP = 512 * 1024;

/** @param {Document} d @param {string} tag @param {string} [cls] @param {string} [text] */
const el = (d, tag, cls, text) => {
  const e = d.createElement(tag);
  if (cls) e.className = cls;
  if (text) e.textContent = text;
  return e;
};

/**
 * Opens the session of ticket `n`.
 * @param {any} P the page's context: call, api, d, w @param {number} n
 */
export function openSession(P, n) {
  const d = /** @type {Document} */ (P.d), w = /** @type {Window} */ (P.w);
  const dlg = /** @type {HTMLDialogElement} */ (el(d, "dialog", "obeya-sheet obeya-wide obeya-session"));
  dlg.setAttribute("aria-labelledby", "obeya-session-title");
  const head = el(d, "div", "obeya-sheet-head"), hd = el(d, "div");
  const h2 = el(d, "h2", undefined, "Session of #" + n); h2.id = "obeya-session-title";
  const state = el(d, "div", "obeya-sheet-meta", "Reading the session…");
  state.setAttribute("role", "status");
  hd.append(h2, state);
  const latest = /** @type {HTMLButtonElement} */ (el(d, "button", "obeya-btn", "Jump to the latest"));
  latest.type = "button"; latest.hidden = true;
  const close = /** @type {HTMLButtonElement} */ (el(d, "button", "obeya-close", "×"));
  close.type = "button"; close.setAttribute("aria-label", "Close");
  head.append(hd, latest, close);
  const log = el(d, "pre", "obeya-session-log");
  log.setAttribute("aria-busy", "true");
  log.tabIndex = 0;
  dlg.append(head, log, el(d, "p", "obeya-pv-note", "Work in progress is never pulled from the production line. This view only reads it."));
  d.body.append(dlg);

  let next = /** @type {number | null} */ (null), run = "", follow = true, open = true, timer = 0;
  const atEnd = () => log.scrollHeight - log.scrollTop - log.clientHeight < 24;
  log.addEventListener("scroll", () => { follow = atEnd(); latest.hidden = follow; });
  latest.addEventListener("click", () => { follow = true; latest.hidden = true; log.scrollTop = log.scrollHeight; });
  const stop = () => { open = false; w.clearTimeout(timer); };
  close.addEventListener("click", () => dlg.close());
  dlg.addEventListener("click", (e) => { if (e.target === dlg) dlg.close(); });
  dlg.addEventListener("close", () => { stop(); dlg.remove(); });

  async function read() {
    if (!open) return;
    const a = await P.call("GET", P.api + "/t/" + n + "/session" + (next == null ? "" : "?offset=" + next));
    if (!open) return;
    log.removeAttribute("aria-busy");
    if (a.status !== 200) { state.textContent = a.status === 404 ? "This ticket is not open here." : DOWN; return; }
    const b = a.body || {};
    if (!b.run) { state.textContent = "Nothing is being worked on for #" + n + " now."; return; }
    // A new run started: its console starts afresh, from its latest piece.
    if (run && b.run !== run && next != null) { run = b.run; next = null; log.textContent = ""; return read(); }
    run = b.run;
    if (b.text) {
      log.append(d.createTextNode(b.text));
      if ((log.textContent || "").length > KEEP) log.textContent = (log.textContent || "").slice(-KEEP);
      if (follow) log.scrollTop = log.scrollHeight;
    }
    next = typeof b.next === "number" ? b.next : next;
    state.textContent = b.live ? "Live: the work goes on while you read." : "The work has ended. This is its last session.";
    if (b.live) timer = w.setTimeout(read, EVERY);
  }
  dlg.showModal();
  read();
}
