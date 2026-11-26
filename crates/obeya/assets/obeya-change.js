// Many people, no locks (the spec, section 15): the factory can change
// under a person at any time. When a view they have open changes, one quiet
// line says what changed and who did it. Another person is never named, as
// their chats are private: a press on a ticket is a factory fact, done by
// "someone". Pure.

/**
 * @typedef {{ stage?: string, release?: string | null, hold?: boolean, acts?: number }} Seen
 *   what the person saw of a ticket: its stage's name, its release, whether
 *   it is held, how many millwright actions it shows
 * @typedef {{
 *   n?: number, was?: Seen, now?: Seen, releases?: boolean, unread?: boolean,
 *   wasUnread?: boolean, here: boolean, there: boolean
 * }} Change
 *   `here`: the person pressed for it in this window; `there`: in another
 *   window of theirs; `releases`: the board the person has open changed;
 *   `unread`: the releases cannot be read, so no release is told (OB-57),
 *   nor as they come back (`wasUnread`, OB-115); a real move then is
 *   not told, and the ticket view shows it
 */

/** @param {Change} c @returns {string | null} the line, or nothing to say */
export function note(c) {
  if (c.here) return null;
  const mine = c.there ? "you, in another window" : null;
  if (c.releases) return "The milestones changed, by " + (mine || "someone") + ". They are read again.";
  const was = c.was || {}, now = c.now || {}, n = "#" + c.n;
  if ((now.acts || 0) > (was.acts || 0)) return n + " changed, by " + (mine || "the millwright") + ".";
  if (now.stage !== was.stage) return n + " moved to " + now.stage + ", by " + (mine || "the factory") + ".";
  if (now.release !== was.release && !c.unread && !c.wasUnread) return n + " moved to another release, by " + (mine || "someone") + ".";
  if (!!now.hold !== !!was.hold) return n + (now.hold ? " is on hold" : " is off hold") + ", by " + (mine || "someone") + ".";
  return null;
}
