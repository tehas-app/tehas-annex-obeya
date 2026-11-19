// The side's model: seven rows a list, "View all" for the rest. A reminder
// is only for a chat not in view. Pure.
import { chatKind, chatState, chatTitle, short, words } from "./obeya-text.js";
import { ticketOf } from "./obeya-store.js";

export const SHOWN = 7;

/** The chats the side lists: named, about a ticket, or the one in view. @param {import("./obeya-store.js").State} s */
export const listed = (s) => s.chats.filter((c) => c.title || c.kind !== "wizard" || c.cid === s.cur.cid);

/** What needs the person, but a reminder of the chat in view. @param {import("./obeya-store.js").State} s */
export const needs = (s) => s.needs.filter((x) => !x.cid || x.cid !== s.cur.cid);

/** @param {import("./obeya-store.js").State} s @param {DOMStringMap} _p @param {number} now */
export function model(s, _p, now) {
  const cur = s.cur, nd = needs(s), ch = listed(s);
  const recent = s.recent.map((r) => ({ r, t: ticketOf(s, r.n) })).filter((x) => x.t);
  return {
    tab: s.tab,
    needs: nd.slice(0, SHOWN).map((x) => x.cid
      ? { cid: x.cid, text: x.text, sub: chatTitle(s.chats.find((c) => c.cid === x.cid) || { cid: x.cid, helper: "", title: null, kind: "wizard", ticket: null, draft: "none", filed: null }) }
      : { n: x.n, kind: x.kind, text: x.text, current: cur.n === x.n }),
    needsN: nd.length, nudge: nd.some((x) => !!x.cid),
    chats: ch.slice(0, SHOWN).map((c) => {
      const n = c.kind === "wizard" ? c.filed : c.ticket;
      return { cid: c.cid, cls: chatKind(c)[1], n, epic: c.kind === "epic" || !!c.joined, chip: c.draft === "open" || c.draft === "kept" ? "Draft" : "New",
        title: c.title || "New chat", name: chatTitle(c), busy: c.busy, m: short(c.at, now), unread: c.unread,
        state: chatState(c), pinned: c.pinned, current: c.cid === cur.cid, own: !!(c.title || c.kind !== "wizard") };
    }),
    chatsN: ch.length,
    recent: recent.slice(0, SHOWN).map(({ r, t }) => {
      const tk = /** @type {import("./obeya-store.js").Ticket} */ (t);
      return { n: r.n, title: tk.title, stage: tk.stage, words: words(tk), m: short(r.at, now), current: cur.n === r.n };
    }),
    recentN: recent.length, down: !s.readable,
  };
}
