// The list's model: what a "View all" lists, sorted and filtered by its
// address (obeya-types.d.ts, ListSpec). Pure.
import { STAGES, stageKey, stageName, stageNameOf, words } from "./obeya-stage-words.js";
import { chatKind, chatState, chatTitle } from "./obeya-chat-words.js";
import { DOWN, PLACES_UNREAD, SEARCH_UNREAD, ago, releasesSaid } from "./obeya-text.js";
import { leftOutOf, ticketOf } from "./obeya-store.js";
import { mark, releaseTitle, whoOf } from "./obeya-search.model.js";
import { listed, needs } from "./obeya-side.model.js";
import { order } from "./obeya-route.js";

/** @import { Extra, ListCol as Col, ListModel, ListRow as Row, ListSpec, Local, State, Ticket } from "./obeya-types" */
/** @import { ListRoute } from "./obeya-route.js" */

const ORDER = Object.fromEntries(STAGES.concat([["other"]]).map(([k], i) => [k, i]));
const RELS = ["current", "next", "backlog"];
/** @type {Col[]} */
const TICKET_COLS = [{ key: "n", label: "#", cls: "obeya-num" }, { key: "title", label: "Ticket" }, { key: "stage", label: "Stage" }, { key: "epic", label: "Epic" }, { key: "rel", label: "Release" }];

/** @param {State} s @param {Ticket[]} ts @param {Extra} [extra] @returns {Row[]} */
function ticketRows(s, ts, extra) {
  return ts.map((t) => {
    const ep = t.epic ? ticketOf(s, t.epic) : null, rel = s.placesUnread ? "Unreadable" : releaseTitle(s, t.release), name = stageNameOf(t);
    return { text: [t.n, t.title, name, ep ? ep.title : "", rel].join(" "), current: s.cur.n === t.n, open: { n: t.n },
      cells: { n: "#" + t.n, title: t.title, stage: { tag: name, cls: "obeya-s-" + stageKey(t) }, epic: ep ? ep.title : "On its own", rel, ...(extra ? extra(t).cells : {}) },
      sort: { n: t.n, title: t.title, stage: ORDER[stageKey(t)], epic: ep ? ep.title : "~", rel: RELS.indexOf(t.release || "") + 1 || 9, ...(extra ? extra(t).sort : {}) } };
  });
}

/** @param {State} s @param {number} now @returns {ListSpec} */
export function spec(s, now) {
  const l = /** @type {ListRoute} */ (s.list), ts = s.tickets || [];
  if (l.kind === "chats") {
    const cs = listed(s);
    return { title: "All chats", sub: cs.length + " conversations, newest first", ready: true,
      cols: [{ key: "title", label: "Chat" }, { key: "kind", label: "Kind" }, { key: "state", label: "Status" }, { key: "at", label: "Last active", cls: "obeya-n" }],
      rows: cs.map((c) => { const [kind, cls] = chatKind(c); return { text: chatTitle(c) + " " + kind + " " + chatState(c), current: c.cid === s.cur.cid, open: { cid: c.cid },
        cells: { title: chatTitle(c), kind: { tag: kind, cls }, state: chatState(c), at: ago(c.at, now) }, sort: { title: chatTitle(c), kind, state: chatState(c), at: now - c.at } }; }) };
  }
  if (l.kind === "recent") {
    const rs = s.recent.filter((r) => ticketOf(s, r.n));
    return { title: "Tickets you opened", sub: rs.length + " tickets, the latest first", ready: !!s.tickets,
      cols: [{ key: "n", label: "#", cls: "obeya-num" }, { key: "title", label: "Ticket" }, { key: "stage", label: "Stage" }, { key: "rel", label: "Release" }, { key: "t", label: "Opened", cls: "obeya-n", dir: "desc" }],
      rows: ticketRows(s, rs.flatMap((r) => ticketOf(s, r.n) || []), (t) => { const r = rs.find((x) => x.n === t.n) || { at: 0 }; return { cells: { t: ago(r.at, now) }, sort: { t: r.at } }; }) };
  }
  if (l.kind === "needs") {
    const nd = needs(s);
    /** @type {Row[]} */
    const left = nd.flatMap((x) => x.cid ? [x] : []).map((x) => { const c = s.chats.find((k) => k.cid === x.cid), title = c ? chatTitle(c) : "A chat";
      return { text: title + " " + x.text, open: { cid: x.cid }, cells: { n: "", title, stage: "", epic: "", rel: "", state: x.text, at: ago(x.at, now) }, sort: { n: 0, title, stage: 9, epic: "~", rel: 9, state: x.text, at: now - x.at } }; });
    const tk = nd.filter((x) => !x.cid).map((x) => ({ x, t: ticketOf(s, x.n) })).filter((y) => y.t);
    return { title: "Needs you", sub: nd.length + " things, waiting longest first", ready: !!s.tickets,
      cols: TICKET_COLS.concat([{ key: "state", label: "Status" }, { key: "at", label: "Since", cls: "obeya-n", dir: "desc" }]),
      rows: left.concat(ticketRows(s, tk.flatMap((y) => y.t || []), (t) => { const x = (tk.find((y) => y.x.n === t.n) || { x: { text: "" } }).x; return { cells: { state: x.text, at: "" }, sort: { state: x.text, at: 0 } }; })) };
  }
  if (l.kind === "search") {
    const h = s.listHits, w = s.listQ, down = h && h.down ? SEARCH_UNREAD : "";
    if (l.in === "chats") return { title: "“" + w + "” in your chats", sub: (h ? h.messages.length : 0) + " messages, newest first", ready: !!h, down,
      cols: [{ key: "text", label: "Message" }, { key: "who", label: "From" }, { key: "chat", label: "Chat" }, { key: "at", label: "When", cls: "obeya-n" }],
      rows: (h ? h.messages : []).map((x) => { const who = whoOf(x); return { text: x.snippet, open: { cid: x.cid, seq: x.seq },
        cells: { text: { mark: mark(x.snippet, w) }, who, chat: x.title, at: ago(x.at, now) },
        sort: { text: x.snippet, who, chat: x.title, at: now - x.at } }; }) };
    const found = (h ? h.tickets : []).flatMap((x) => ticketOf(s, x.n) || []);
    return { title: "“" + w + "” in tickets", sub: found.length + " tickets", ready: !!h && !!s.tickets, down, cols: TICKET_COLS, rows: ticketRows(s, found) };
  }
  if (l.kind === "release") {
    // Unread releases place no ticket, and never load forever (OB-109).
    const one = l.release !== "all" ? l.release : null, down = s.readable ? s.noReleases || releasesSaid(s.releasesError) || (s.placesUnread ? PLACES_UNREAD : "") : "";
    const here = ts.filter((t) => !down && (one ? t.release === one : RELS.includes(t.release || "")));
    return { title: !one ? "Tickets by release" : down ? one[0].toUpperCase() + one.slice(1) : releaseTitle(s, one), sub: down ? "" : here.length + " tickets" + (one ? "" : ", in release order"), ready: !!s.tickets && !!s.releases, down, cols: TICKET_COLS, rows: ticketRows(s, here) };
  }
  const st = l.kind === "stage" ? l.stage : null, here = st ? ts.filter((t) => stageKey(t) === st) : ts;
  return { title: st ? stageName(st) : "All tasks", sub: here.length + (st ? " tickets" : " tickets, by stage"), ready: !!s.tickets,
    cols: TICKET_COLS.concat([{ key: "words", label: "Status" }]), rows: ticketRows(s, here, (t) => ({ cells: { words: words(t) }, sort: { words: words(t) } })) };
}

/** @param {State} s @param {unknown} _p @param {number} now @param {Local} z @returns {ListModel} */
export function model(s, _p, now, z) {
  if (!s.list) return { open: false };
  const sp = spec(s, now), l = s.list, [by, to] = order(l);
  const sort = sp.cols.some((c) => c.key === l.sort) || l.sort === by ? /** @type {string} */ (l.sort || by) : by;
  const dir = l.dir || (l.sort ? (sp.cols.find((c) => c.key === sort) || { dir: "" }).dir || "asc" : to);
  const f = (l.filter || "").trim().toLowerCase(), k = dir === "desc" ? -1 : 1;
  const rows = sp.rows.filter((r) => !f || r.text.toLowerCase().includes(f)).sort((a, b) => {
    const x = a.sort[sort], y = b.sort[sort];
    return (typeof x === "number" && typeof y === "number" ? x - y : z.compare(String(x), String(y))) * k;
  });
  const tk = !(l.kind === "chats" || (l.kind === "search" && l.in === "chats"));
  return { open: true, down: sp.down || (!s.readable && tk ? DOWN : ""), leftOut: tk ? leftOutOf(s, s.leftOut) : null, places: tk && s.placesUnread ? PLACES_UNREAD : "", ready: sp.ready, title: sp.title, sub: sp.sub, filter: l.filter || "", sort, dir, cols: sp.cols, rows: rows.map((r) => ({ cells: sp.cols.map((c) => r.cells[c.key] ?? ""), current: !!r.current, open: r.open })) };
}
