// The shape of what the models take, and the lookups they make in it. Pure:
// the person's state is a page store (obeya-page.state.js), the factory's
// tickets and releases are feeds (obeya-data.render.js), and the islands
// put them together (obeya-parts.render.js).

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
