// The close ways: how a ticket closes, and the logbook kinds a closing
// reads. Pure.
/** @import { Entry, IsKind, TicketView, ViewAction } from "./obeya-types" */
import { shipped } from "./obeya-stage-words.js";

/** The ways to close a ticket (D15): the tracker's word, the dialog's label, and how it reads after "closed as". */
export const CLOSE_AS = [["completed", "Done", "done"], ["not_planned", "Not planned", "not planned"], ["duplicate", "Duplicate", "a duplicate"]];
/**
 * The ways industry lists a close as taking, or null when the list does not
 * read: a close is never offered on a guess.
 * @param {ViewAction | null | undefined} a an action of industry's view
 * @returns {string[] | null}
 */
export function closeReasons(a) {
  const r = a && Array.isArray(a.reasons) ? a.reasons : null;
  return r && r.length && new Set(r).size === r.length && r.every((/** @type {unknown} */ x) => CLOSE_AS.some(([k]) => k === x)) ? r : null;
}

/**
 * How a closing entry reads: the pill's words, which name how when industry
 * says, and how it reads after "closed as". A way industry does not name is
 * not guessed.
 * @param {Entry} e a logbook entry of kind "closed"
 */
export function closeWordsOf(e) {
  const as = CLOSE_AS.find(([k]) => k === e.reason);
  return { says: "Closed" + (as ? " (" + as[1].toLowerCase() + ")" : ""), as: as ? as[2] : "" };
}

/**
 * A ticket's closing, or null: only while the view says it is closed, and
 * from its last closing no reopening followed.
 * @param {TicketView | null} v industry's view of the ticket, or null
 */
export function closedOf(v) {
  if (!v || !(shipped(v.stage) || (v.state && v.state.kind === "done"))) return null;
  const e = [...v.log].reverse().find((x) => x && (closed(x) || reopened(x)));
  return e && closed(e) ? closeWordsOf(e) : null;
}

/**
 * A closed ticket's stages: none is current, none has a place in line or a
 * fact, and none is ticked, Shipped least of all: closing is not shipping.
 * @param {{ key: string, name: string, mark: string, small: string }[]} list
 */
export const closedStages = (list) => list.map((x) => ({ key: x.key, name: x.name.replace(/, paused$/, ""), mark: "todo", small: "" }));

// The logbook entry kinds a closing reads.
/** @type {IsKind} */
const kind = (k) => (a) => a.kind === k;
export const opened = kind("opened");
export const closed = kind("closed");
const reopened = kind("reopened");
