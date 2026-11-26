// The lookups the models make in what they take (obeya-types.d.ts, State). Pure.
import { chatAt } from "./obeya-route.js";

/**
 * @typedef {import("./obeya-types").Chat} Chat
 * @typedef {import("./obeya-types").Line} Line
 * @typedef {import("./obeya-types").Ticket} Ticket
 * @typedef {import("./obeya-types").Open} Open
 * @typedef {import("./obeya-types").State} State
 * @typedef {import("./obeya-types").Person} Person
 */

/** One ticket by number, from the tickets as last read. @param {State} s @param {number | null | undefined} n */
export const ticketOf = (s, n) => (s.tickets || []).find((t) => t.n === n) || null;
/** @param {State} s */
export const places = (s) => s.releases?.places || [];
/** @param {State} s @param {string | null | undefined} w */
export const placeOf = (s, w) => places(s).find((x) => x.slot === w);

/** OB-66 (LeftOutLine). @param {State} s @param {import("./obeya-types").LeftOut[]} [l] */
export const leftOutOf = (s, l) => (l?.length ? { says: l.length + " ticket" + (l.length > 1 ? "s" : "") + " cannot be read now: ",
  links: l.map((x) => ({ n: x.issue, href: chatAt(s.base, { n: x.issue }), why: x.why })) } : null);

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
