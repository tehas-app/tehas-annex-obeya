// Waiting for what a check needs, rather than for a fixed time. The pages
// answer on their own clock: the prototype's helper thinks for a while, the
// built Obeya's fixture answers after its own delays, and a slow machine
// stretches both. A fixed wait either races them or makes every run slow,
// so the oracle polls for the state it is about to read or press.

/** How long a state may take to show before the check reads it as it is. */
export const DEADLINE = 20000;
const EVERY = 20;
/** How long the page must have heard nothing new before a press. */
const QUIET = 200;

/**
 * Calls `cond` until it gives something truthy, and resolves with that.
 * At the deadline it resolves with what `cond` gives then, so the check that
 * reads it fails as it would have, with nothing thrown. A `cond` that throws
 * counts as not yet.
 * @template T
 * @param {() => T} cond
 * @param {number} [ms]
 * @returns {Promise<T>}
 */
export async function until(cond, ms = DEADLINE) {
  const end = Date.now() + ms;
  for (;;) {
    let v;
    try { v = cond(); } catch (_) { v = undefined; }
    if (v || Date.now() >= end) return /** @type {T} */ (v);
    await new Promise((r) => setTimeout(r, EVERY));
  }
}

/**
 * The waits a page `p` gets from a driver, built on its `d`, `all` and
 * `byText`, and on `heard`, when the page last heard from its server (now,
 * while a call is out). The prototype has no server and no `heard`, so it
 * is always quiet.
 * @param {any} p
 */
export function waits(p) {
  /** Once the page has no call out and has heard nothing new for a moment. */
  const quiet = () => until(() => Date.now() - (p.heard ?? 0) >= QUIET);
  const enabled = (sel, text) => p.all(sel).find((e) => e.textContent.includes(text) && !e.disabled);
  return {
    until,
    quiet,
    /**
     * Presses the first enabled element matching `sel` whose text includes
     * `text`, once there is one and the page is quiet, and resolves with it.
     * A press acts on the page as it stands, so it waits until the page has
     * heard what the server said last: the built page sends the version of
     * the chat it knows, and for every press but a choice one a moment old
     * is refused.
     */
    async press(sel, text = "") {
      await until(() => enabled(sel, text));
      await quiet();
      const b = await until(() => enabled(sel, text));
      if (!b) throw new Error("nothing to press at " + sel + (text ? " with " + JSON.stringify(text) : ""));
      b.click();
      return b;
    },
    /** The first element matching `sel` whose text includes `text`, once there is one. */
    find: (sel, text = "") => until(() => p.byText(sel, text)),
    /** The first element matching `sel`, once there is one. */
    one: (sel) => until(() => p.d.querySelector(sel)),
    /**
     * The helper's answer to the person's last message that includes `text`:
     * resolves with the last bot message once one follows that message and
     * the helper has stopped thinking.
     */
    reply: (text) => until(() => {
      const me = p.all(".obeya-msg.obeya-me").filter((m) => m.textContent.includes(text)).pop();
      const bots = p.all(".obeya-say.obeya-bot");
      const after = me && bots.filter((b) => me.compareDocumentPosition(b) & 4 /* follows */);
      const thinking = p.d.getElementById("obeya-thinking");
      if (!after || !after.length || (thinking && !thinking.hidden)) return null;
      const last = after[after.length - 1];
      return last.querySelector(".obeya-msg") || last;
    }),
    /** Once nothing on the page is drawn as loading. */
    drawn: () => until(() => !p.d.querySelector('.obeya-skel-wrap, body[aria-busy="true"]')),
    /**
     * Searches for `word` and resolves with the hits once the results for it
     * are drawn: "Searching…" shows while the words settle.
     */
    async search(word) {
      const q = p.d.getElementById("obeya-q");
      q.value = word; q.dispatchEvent(new p.w.Event("input"));
      await new Promise((r) => setTimeout(r, EVERY)); // the page draws "Searching…" first
      await until(() => {
        const res = p.d.getElementById("obeya-results");
        return !res.hidden && res.childElementCount > 0 && !res.querySelector(".obeya-searching");
      });
      return p.all("#obeya-results .obeya-hit");
    },
  };
}
