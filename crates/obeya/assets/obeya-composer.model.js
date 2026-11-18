// The message box's model: what it asks for, and what autocomplete offers.
// Another person's chat is never offered: only the person's own are here.
import { chatTitle, words } from "./obeya-text.js";
import { ticketOf } from "./obeya-store.js";

/** Where a command comes from. @param {any} c @param {string} login */
export const source = (c, login) => (c.builtin ? "built in" : !c.by || c.by === login ? (c.shared ? "yours, shared" : "yours") : "from @" + c.by + (c.cid ? " · chat #" + c.cid : ""));

/** @param {import("./obeya-store.js").State} s */
export function model(s) {
  const c = s.cur.chat, n = c && c.kind !== "wizard" ? c.ticket : s.cur.n, t = ticketOf(s, n);
  return {
    placeholder: n ? (t && t.frozen && c && c.kind === "ticket" ? "Leave a comment. It is answered when the work on #" + n + " is done" : "Ask anything about #" + n) : "Tell me what you need, in your own words",
    key: s.factory + ":" + (s.cur.cid || (n ? "t" + n : "new")),
    attachments: s.attachments,
    commands: s.commands.map((x) => ({ name: x.name, text: x.text, src: source(x, s.login) })),
    chats: s.chats.filter((x) => x.cid !== s.cur.cid && (x.title || x.kind !== "wizard")).map((x) => ({ cid: x.cid, helper: x.helper, title: chatTitle(x) })),
    tickets: (s.tickets || []).map((x) => ({ n: x.n, title: x.title, words: words(x) })),
    prefill: s.prefill || null,
    uploads: s.uploads.map((u) => ({ key: u.key, name: u.name, size: u.size, done: !!u.id })),
  };
}

/**
 * What autocomplete offers for the text before the caret: commands after a
 * "/" at the start, the person's chats and the tickets after a "#".
 * @param {string} upto @param {ReturnType<typeof model>} m
 * @returns {{ start: number, items: { insert: string, label: string, sub: string, src: string }[] } | null}
 */
export function suggest(upto, m) {
  const slash = upto.match(/^\/([a-z0-9-]*)$/i), hash = upto.match(/(^|\s)#([a-z0-9]*)$/i);
  if (slash) {
    const w = slash[1].toLowerCase();
    return { start: 0, items: m.commands.filter((x) => x.name.startsWith(w)).map((x) => ({ insert: "/" + x.name + " ", label: "/" + x.name, sub: x.text, src: x.src })) };
  }
  if (!hash) return null;
  const w = hash[2].toLowerCase();
  const chats = m.chats.filter((x) => x.cid.startsWith(w) || x.title.toLowerCase().includes(w) || x.helper.toLowerCase().startsWith(w)).slice(0, 4)
    .map((x) => ({ insert: x.helper + "#" + x.cid + " ", label: x.helper + "#" + x.cid, sub: x.title, src: "your chat" }));
  const ts = m.tickets.filter((x) => String(x.n).startsWith(w) || x.title.toLowerCase().includes(w)).slice(0, 5)
    .map((x) => ({ insert: "#" + x.n + " ", label: "#" + x.n, sub: x.title, src: "ticket · " + x.words }));
  return { start: upto.length - w.length - 1, items: chats.concat(ts) };
}
