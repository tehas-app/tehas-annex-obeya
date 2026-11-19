// The person's state as the page knows it: what /state and the live stream
// said, what is open, and which presses are on their way. Islands draw from
// it and subscribe; only the page's controller writes it. A change is told
// once, after the work that made it, so a press can show it is busy on the
// very button pressed before anything is drawn again.

/**
 * @typedef {{ cid: string, helper: string, title: string | null, kind: string, ticket: number | null,
 *   draft: string, filed: number | null, joined?: boolean, pinned: boolean, unread: string | null, busy: boolean,
 *   waiting: boolean, at: number, version: number }} Chat
 * @typedef {{ seq: number, at: number, who: string, text: string, files?: any[], choices?: any,
 *   press?: any, adds?: { n: number, point: string }, draft?: any, status?: any, queued?: string | null, after?: number,
 *   failed?: boolean }} Line
 * @typedef {{ n: number, title: string, url: string, author: string, stage: string, kind: string, says: string, urgent: boolean,
 *   frozen: boolean, pinned: boolean, epic: number | null, isEpic: boolean, parts: number[],
 *   release: string | null, hold: any, asked: boolean, tryIt?: { url: string, host: string } | null }} Ticket
 * @typedef {{ cid: string | null, n: number | null, chat: Chat | null, lines: Line[], missing: boolean,
 *   loading: boolean, found: number | null, ref?: import("./obeya-route.js").ChatRef }} Open
 * @typedef {{
 *   login: string, factory: string, base: string, version: string, attachments: boolean, canFile: boolean,
 *   phase: string, error: string, skew: number,
 *   chats: Chat[], pins: string[], anchors: { tasks: boolean, milestones: boolean },
 *   recent: { n: number, at: number }[], needs: any[], commands: any[],
 *   tickets: Ticket[] | null, readable: boolean, down: boolean, releases: any, releasesError?: string,
 *   cur: Open, view: any, mega: string | null, tab: string,
 *   sheet: { kind: string, plan?: any, want?: boolean, save?: string } | null,
 *   list: import("./obeya-route.js").ListRoute | null, listQ: string, listHits: any,
 *   q: string, hits: any, searching: boolean, folded: boolean,
 *   busy: Record<string, boolean>, uploads: any[], prefill?: { text: string, k: number } | null
 * }} State
 */

/** @param {State} init */
export function createStore(init) {
  let s = init, told = true, open = true;
  /** @type {Set<() => void>} */
  const subs = new Set();
  return {
    get s() { return s; },
    /** @param {Partial<State>} patch */
    set(patch) {
      if (!open) return;
      s = { ...s, ...patch };
      if (!told) return;
      told = false;
      queueMicrotask(() => { told = true; for (const fn of [...subs]) fn(); });
    },
    /** @param {string} key @param {boolean} on */
    busy(key, on) {
      const b = { ...s.busy };
      if (on) b[key] = true; else delete b[key];
      this.set({ busy: b });
    },
    /** Nothing more is told or drawn: the page has stopped. */
    close() { open = false; subs.clear(); },
    /** @param {() => void} fn */
    subscribe(fn) { subs.add(fn); return () => { subs.delete(fn); }; },
  };
}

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
