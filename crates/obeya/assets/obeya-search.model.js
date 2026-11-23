// Search's model: the person's own chats and the tickets that match, in that
// order; in each, exact ones first, the ones that mean the same marked
// "related". Pure.
import { chatKind, short, stageKey, words } from "./obeya-text.js";
import { ticketOf } from "./obeya-store.js";

/** The words around a match, to mark it. @param {string} text @param {string} word */
export function mark(text, word) {
  const at = word ? text.toLowerCase().indexOf(word.toLowerCase()) : -1;
  if (at < 0) return [text, "", ""];
  const from = Math.max(0, at - 40), to = Math.min(text.length, at + word.length + 70);
  return [(from ? "..." : "") + text.slice(from, at), text.slice(at, at + word.length), text.slice(at + word.length, to) + (to < text.length ? "..." : "")];
}

/** A release's title by its word, as the board names it. @param {import("./obeya-store.js").State} s @param {string | null} word */
export const releaseTitle = (s, word) => (((s.releases || {}).slots || []).find((/** @type {any} */ x) => x.slot === word) || {}).title || word || "No release";

/** @param {import("./obeya-store.js").State} s @param {DOMStringMap} _p @param {number} now */
export function model(s, _p, now) {
  const h = s.hits, q = s.q;
  /** @param {any[]} xs exact ones first, as found */
  const exactFirst = (xs) => xs.filter((x) => !x.related).concat(xs.filter((x) => x.related));
  const messages = h ? exactFirst(h.messages.map((/** @type {any} */ x) => {
    const c = s.chats.find((k) => k.cid === x.cid);
    return { cid: x.cid, seq: x.seq, cls: c ? chatKind(c)[1] : "obeya-k-wizard", where: (x.who === "person" ? "@" + s.login : "Helper") + " in " + x.title + " · " + short(x.at, now), snip: mark(x.snippet, q), related: !!x.related };
  })) : [];
  const tickets = h ? exactFirst(h.tickets.map((/** @type {any} */ t) => ({ n: t.n, cls: "obeya-s-" + stageKey(t), where: releaseTitle(s, t.release) + " · " + words(ticketOf(s, t.n) || t) + (t.pull ? " · pull request #" + t.pull : ""), snip: mark(t.title, q), related: !!t.related }))) : [];
  return {
    q, open: !!q && !s.folded, searching: s.searching || !h, messages, tickets,
    groups: [{ title: "In your chats", kind: "chats", hits: messages }, { title: "Tickets", kind: "tickets", hits: tickets }],
  };
}
