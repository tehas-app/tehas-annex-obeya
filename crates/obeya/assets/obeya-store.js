// The lookups the models make in what they take (obeya-types.d.ts, State). Pure.
import { minor } from "./obeya-text.js";

/**
 * @typedef {import("./obeya-types").Chat} Chat
 * @typedef {import("./obeya-types").Line} Line
 * @typedef {import("./obeya-types").Ticket} Ticket
 * @typedef {import("./obeya-types").State} State
 * @typedef {import("./obeya-types").Person} Person
 */

/** One ticket by number, from the tickets as last read. @param {State} s @param {number | null | undefined} n */
export const ticketOf = (s, n) => (s.tickets || []).find((t) => t.n === n) || null;
/** @param {State} s */
export const places = (s) => s.releases?.places || [];
/** @param {State} s @param {string | null | undefined} w */
export const placeOf = (s, w) => places(s).find((x) => x.slot === w);
/** The releases a ticket or an epic can be moved to. @param {State} s */
export const releaseChoices = (s) => places(s).filter((x) => x.title).map((x) => ({ slot: x.slot, label: minor(x.title) + " (" + x.slot + ")" }));
export const MOVE = "move:";

/** The lookups Markdown links with. @param {State} s */
export function refs(s) {
  return {
    base: s.base,
    /** @param {number} n */
    ticket: (n) => { const t = ticketOf(s, n); return t ? t.title : null; },
    /** @param {string} cid */
    chat: (cid) => { const c = s.chats.find((x) => x.cid === cid); return c ? { helper: c.helper, title: c.title || "New chat" } : null; },
  };
}
