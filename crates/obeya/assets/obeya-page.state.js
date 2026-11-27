// The person's state, one kit page store (kit/state.js): what /state and
// the live stream said, and what is open; the tickets, releases and a
// ticket's view are the kit's feeds (obeya-data.render.js). Islands read it
// reactively; only its actions write it. The keys this browser keeps too.
import { pageStore } from "./kit/state.js";
import { LIVE } from "./obeya-events.js";

/** @typedef {import("./obeya-store.js").Person} State */
/** @typedef {import("./obeya-store.js").Chat} Chat @import { LiveEvent, StateBody, Upload } from "./obeya-types" */

/** This browser's own keys; a draft's and a column's are prefixes. */
export const KEPT = { logHidden: "obeya-log-hidden", folded: "obeya-preview-folded", draft: "obeya-draft:", col: "obeya-col-" };

/** The state before /state is read. @returns {State} */
export const blank = () => ({
  login: "", factory: "", base: "", version: "", attachments: false, canFile: true,
  phase: "loading", error: "", skew: 0, chats: [], pins: [], anchors: { tasks: false, milestones: false }, toured: true, recent: [], needs: [], commands: [],
  cur: { cid: null, n: null, chat: null, lines: [], missing: false, loading: false, found: null },
  mega: null, tab: "chats", sheet: null, list: null, listQ: "", listHits: null, q: "", hits: null, searching: false, folded: false,
  uploads: [], prefill: null, logHidden: false,
});

/** @param {Chat[]} cs */
const sortChats = (cs) => [...cs].sort((a, b) => b.at - a.at);

/**
 * A chat as the server last said it, into the list, the pins and the chat
 * in view. @param {State} d @param {Chat} c
 */
function upsert(d, c) {
  d.chats = sortChats(d.chats.filter((x) => x.cid !== c.cid).concat([c]));
  d.pins = c.pinned ? (d.pins.includes(c.cid) ? d.pins : d.pins.concat([c.cid])) : d.pins.filter((p) => p !== c.cid);
  if (d.cur.cid === c.cid) d.cur = { ...d.cur, chat: c };
}

export const usePage = pageStore("obeya-page", {
  state: blank,
  actions: (set) => ({
    /** Replaces the named top-level parts of the state. @param {Partial<State>} p */
    patch(p) { set((d) => { Object.assign(d, p); }); },
    /** The view's save alone, while it is of `kind`. @param {string} kind @param {string} save */
    save(kind, save) { set((d) => { if (d.sheet?.kind === kind) d.sheet.save = save; }); },
    /** Merges `p` into what is open. @param {Partial<State["cur"]>} p */
    cur(p) { set((d) => { d.cur = { ...d.cur, ...p }; }); },
    /**
     * A line of chat `cid`, in place of the one with its number or after
     * the last, when that chat is still the one in view.
     * @param {string} cid @param {import("./obeya-store.js").Line} l
     */
    line(cid, l) {
      set((d) => {
        if (d.cur.cid !== cid) return;
        const lines = d.cur.lines, i = lines.findIndex((x) => x.seq === l.seq);
        d.cur = { ...d.cur, lines: i >= 0 ? lines.map((x, k) => (k === i ? l : x)) : lines.concat([l]) };
      });
    },
    /** A chat's version, by the server's last answer. @param {string} cid @param {number} version */
    version(cid, version) {
      set((d) => {
        const c = d.chats.find((x) => x.cid === cid);
        if (c) upsert(d, { ...c, version });
      });
    },
    /** A file of the box's tray, added, uploaded (with its id) or taken out. @param {Partial<Upload> & { key: string }} u @param {boolean} [out] */
    upload(u, out) {
      set((d) => {
        const here = d.uploads.some((x) => x.key === u.key);
        d.uploads = out ? d.uploads.filter((x) => x.key !== u.key) : here ? d.uploads.map((x) => (x.key === u.key ? { ...x, ...u } : x)) : d.uploads.concat([{ id: null, name: "", size: 0, ...u }]);
      });
    },
    /** What /state said. @param {StateBody} b */
    took(b) {
      set((d) => {
        Object.assign(d, { login: b.login, canFile: b.canFile !== false, attachments: !!b.attachments, experimental: b.experimental === true, chats: sortChats(b.chats || []), pins: b.pins || [],
          anchors: b.anchors || d.anchors, toured: b.toured !== false, recent: b.recent || [], needs: b.needs || [], commands: b.commands || [], phase: "ready" });
      });
    },
    /** The server's clock less the page's, in ms, as the live stream opened. @param {number} skew */
    clock(skew) { set((d) => { d.skew = skew; }); },
    /** A chat as the server says it now. @param {Chat} c */
    chat(c) { set((d) => { upsert(d, c); }); },
    /** A chat removed here or in another window. @param {string} cid */
    gone(cid) {
      set((d) => {
        d.chats = d.chats.filter((c) => c.cid !== cid);
        d.pins = d.pins.filter((p) => p !== cid);
        d.needs = d.needs.filter((x) => x.cid !== cid);
      });
    },
    /**
     * The live stream's news of the person: a chat, a line in view, a chat
     * gone, what needs them.
     * @param {LiveEvent} event
     */
    live({ data: e }) {
      set((d) => {
        if (e.kind === LIVE.chatChanged) upsert(d, e.chat);
        else if (e.kind === LIVE.lineAdded && e.cid === d.cur.cid) {
          const l = e.line, lines = d.cur.lines, i = lines.findIndex((x) => x.seq === l.seq);
          d.cur = { ...d.cur, lines: i >= 0 ? lines.map((x, k) => (k === i ? l : x)) : lines.concat([l]) };
        } else if (e.kind === LIVE.chatRemoved) {
          d.chats = d.chats.filter((c) => c.cid !== e.cid);
          d.pins = d.pins.filter((p) => p !== e.cid);
          d.needs = d.needs.filter((x) => x.cid !== e.cid);
        } else if (e.kind === LIVE.needsChanged) d.needs = e.needs || [];
      });
    },
  }),
});
