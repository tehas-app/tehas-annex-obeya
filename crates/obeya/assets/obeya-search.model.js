// Search's model: the person's own chats, then the tickets that match, exact
// ones first, those meaning the same "related". Pure.
import { stageKey, words } from "./obeya-stage-words.js";
import { chatKind } from "./obeya-chat-words.js";
import { short } from "./obeya-text.js";
import { placeOf, ticketOf } from "./obeya-store.js";
/** @import { Related, State } from "./obeya-types" */

/** The words around a match. @param {string} text @param {string} word */
export function mark(text, word) {
  const at = word ? text.toLowerCase().indexOf(word.toLowerCase()) : -1;
  if (at < 0) return [text, "", ""];
  const from = Math.max(0, at - 40), to = Math.min(text.length, at + word.length + 70);
  return [(from ? "..." : "") + text.slice(from, at), text.slice(at, at + word.length), text.slice(at + word.length, to) + (to < text.length ? "..." : "")];
}

/** A release's title by its word, as the board names it. @param {State} s @param {string | null} word */
export const releaseTitle = (s, word) => placeOf(s, word)?.title || word || "No release";

/** Who said a hit, as the server words it, or unreadable as a stage is. @param {{ who?: unknown }} x */
export const whoOf = (x) => (typeof x.who === "string" && x.who ? x.who : "Unreadable");

/** @param {State} s @param {unknown} _p @param {number} now */
export function model(s, _p, now) {
  const h = s.hits, q = s.q;
  /** @template {Related} H @param {H[]} xs exact ones first, as found */
  const exactFirst = (xs) => xs.filter((x) => !x.related).concat(xs.filter((x) => x.related));
  const messages = h ? exactFirst(h.messages.map((x) => {
    const c = s.chats.find((k) => k.cid === x.cid);
    return { cid: x.cid, seq: x.seq, cls: c ? chatKind(c)[1] : "obeya-k-wizard", where: whoOf(x) + " in " + x.title + " · " + short(x.at, now), snip: mark(x.snippet, q), related: !!x.related };
  })) : [];
  const tickets = h ? exactFirst(h.tickets.map((t) => ({ n: t.n, cls: "obeya-s-" + stageKey(t), where: (s.placesUnread ? "Unreadable" : releaseTitle(s, t.release)) + " · " + words(ticketOf(s, t.n) || t) + (t.pull ? " · pull request #" + t.pull : ""), snip: mark(t.title, q), related: !!t.related }))) : [];
  return {
    q, open: !!q && !s.folded, searching: s.searching || !h, down: !!h?.down, messages, tickets,
    groups: [{ title: "In your chats", kind: "chats", hits: messages }, { title: "Tickets", kind: "tickets", hits: tickets }],
  };
}
