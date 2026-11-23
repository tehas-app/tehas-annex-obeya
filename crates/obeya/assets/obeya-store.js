// The shape of what the models take, and the lookups they make in it. Pure:
// the person's state is a page store (obeya-page.state.js), the factory's
// tickets and releases are feeds (obeya-data.render.js), and the islands
// put them together (obeya-parts.render.js).

/**
 * @typedef {{ cid: string, helper: string, title: string | null, kind: string, ticket: number | null,
 *   draft: string, filed: number | null, joined?: boolean, pinned: boolean, unread: string | null, busy: boolean,
 *   waiting: boolean, at: number, version: number }} Chat
 * @typedef {{ seq: number, at: number, who: string, text: string, files?: any[], choices?: any,
 *   press?: any, adds?: { n: number, point: string }, edit?: { n: number, titleWas: string, title: string, was: string, body: string, base: string, state: string }, draft?: any, shaped?: string[], status?: any, queued?: string | null, after?: number,
 *   failed?: boolean }} Line
 * @typedef {{ n: number, title: string, url: string, author: string, stage: string, kind: string, says: string, urgent: boolean,
 *   frozen: boolean, pinned: boolean, epic: number | null, isEpic: boolean, parts: number[],
 *   release: string | null, hold: any, asked: boolean, tryIt?: { url: string, host: string } | null, labels?: string[] }} Ticket
 * @typedef {{ cid: string | null, n: number | null, chat: Chat | null, lines: Line[], missing: boolean,
 *   loading: boolean, found: number | null, ref?: import("./obeya-route.js").ChatRef }} Open
 * @typedef {{
 *   login: string, factory: string, base: string, version: string, attachments: boolean, canFile: boolean, experimental?: boolean,
 *   phase: string, error: string, skew: number,
 *   chats: Chat[], pins: string[], anchors: { tasks: boolean, milestones: boolean }, toured: boolean,
 *   recent: { n: number, at: number }[], needs: any[], commands: any[],
 *   tickets: Ticket[] | null, readable: boolean, releases: import("./obeya-answers.js").Releases | null, releasesError?: string, noReleases?: string, view?: any, down?: boolean,
 *   cur: Open, mega: string | null, tab: string,
 *   sheet: { kind: string, plan?: import("./obeya-answers.js").Planned | null, want?: boolean, save?: string } | null,
 *   list: import("./obeya-route.js").ListRoute | null, listQ: string, listHits: any,
 *   q: string, hits: any, searching: boolean, folded: boolean,
 *   busy: Record<string, boolean>, uploads: any[], prefill?: { text: string, k: number } | null,
 *   logHidden: boolean
 * }} State
 * @typedef {Omit<State, "busy" | "tickets" | "readable" | "releases" | "releasesError" | "noReleases" | "view" | "down">} Person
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
