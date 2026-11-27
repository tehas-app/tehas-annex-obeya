// What the page's sources answer, read into what the models take
// (obeya-types.d.ts). Pure.
import { DOWN } from "./obeya-text.js";

/** @import { Body, Pin, Planned, PlannedAnswer, Releases, ReleasesAnswer, ReleasesFed, Sent, TicketsFed, TicketView, ViewAnswer, ViewFed, Why, Work } from "./obeya-types" */

/** The sentence an answer gives for itself, or DOWN. @param {unknown} body */
export const why = (body) => { const e = /** @type {Body} */ (body)?.error; return typeof e === "string" ? e : DOWN; };

/** An answer that says the factory cannot be read now. @param {unknown} body */
export const unreadable = (body) => ({ down: true, error: why(body) });

/** Industry's 404 for a factory that plans no releases (`planned: false`), else unreadable. @param {unknown} body */
export const noReleases = (body) => (/** @type {Body} */ (body)?.planned === false ? { none: why(body) } : unreadable(body));

/** Every status from 400 to 599, read by `fn`: shown in place, never thrown into an island. @param {(body: unknown) => unknown} fn */
const failing = (fn) => Object.fromEntries(Array.from({ length: 200 }, (_, i) => [400 + i, fn]));

/** The statuses of /state that are data: a 401 is a sign-in, the rest the server's sentence. */
export const STATE = { ...failing(unreadable), 401: () => ({ down: true, signIn: true }) };
/** The statuses of /tickets that are data. */
export const TICKETS = failing(unreadable);
/** The statuses of /releases that are data. */
export const RELEASES = { ...failing(unreadable), 404: noReleases };
/** The statuses of a ticket's view that are data. */
export const VIEW = failing(unreadable);

/** @param {number} n @param {boolean} [epic] @returns {Pin} */
export const pinOf = (n, epic = false) => (epic ? { epic: n } : { issue: n });
/** @param {Pin} pin */
export const pinNumber = (pin) => pin.epic || pin.issue || 0;
/** @template {{ pin: Pin }} U @param {U} u @returns {U & Work} */
const workOf = (u) => { const e = u.pin.epic || null; return { ...u, key: e ? "e" + e : "t" + u.pin.issue, epic: e }; };
/** @param {ReleasesAnswer} r @returns {Releases} */
const releasesOf = (r) => ({ places: r.slots.map(({ units, ...x }) => ({ ...x, work: units.map(workOf) })), asOf: r.basis, release: r.release, leftOut: r.left_out });
/** @param {PlannedAnswer} p @returns {Planned} */
export const plannedOf = (p) => ({ board: Object.fromEntries(Object.entries(p.plan.board).map(([k, us]) => [k, us.map(workOf)])), asOf: p.plan.basis, moved: p.moved, urgent: p.urgent });

/** What the models take from /tickets and /releases (State). @param {TicketsFed | null | undefined} tickets @param {ReleasesFed | null | undefined} releases */
export function factory(tickets, releases) {
  const t = tickets && Array.isArray(tickets.tickets) ? tickets.tickets : null;
  const r = releases || { none: "" }, s = Array.isArray(r.slots);
  return {
    tickets: t,
    leftOut: tickets?.left_out,
    placesUnread: tickets?.places_unread,
    readable: !!t,
    releases: s ? releasesOf(/** @type {ReleasesAnswer} */ (r)) : null,
    releasesError: s || r.none ? "" : r.down || (releases && !r.error) ? DOWN : r.error || "The releases are not made yet.",
    noReleases: r.none || "",
  };
}

/** @param {ViewAnswer} v @param {number} n @returns {TicketView} */
function readView(v, n) {
  const { millwright: w, logbook: l, pending: p, progress: g, question: q, ...rest } = v, k = w && w.ask, d = g && g.detail;
  return { ...rest, issue: v.issue || n, log: Array.isArray(l) ? l : [],
    ask: k ? { question: k.question, options: k.answers ? k.options || [] : [] } : null, acts: w && Array.isArray(w.acts) ? w.acts.map((a) => a.what) : [],
    sent: p && typeof p.kind === "string" ? /** @type {Sent} */ (p) : null, stages: g && Array.isArray(g.stages) ? g.stages : null,
    // With changes_unread no pull request is shown, even one industry sent.
    detail: d ? (v.changes_unread ? { ...d, rows: (d.rows || []).map((r) => r.filter((x) => x.kind !== "link")).filter((r) => r.length) } : d) : null,
    answers: q ? q.answers || [] : null, answersWhy: (q && q.why) || null };
}

/** A ticket's view as the models take it, or null with `down`. @param {ViewFed | null | undefined} v @param {number} n */
export const viewOf = (v, n) => (v && !v.down ? { view: readView(v, n), down: false } : { view: null, down: true });

/** What a status means for each ask of the page API, past the rule for all (Why). @type {Record<string, Record<number, Why>>} */
export const MEANS = {
  signIn: {}, signOut: {}, clearHistory: {},
  newChat: {}, chat: { 404: "missing" }, removeChat: { 409: "refused" }, say: { 409: "stale" }, choose: {}, pressLine: {}, draft: {},
  fileDraft: {}, keepDraft: {}, pin: { 409: "refused" }, markRead: {}, upload: { 404: "refused", 413: "too-big" },
  ticketChat: { 404: "missing" }, sessionPage: { 404: "missing" }, act: {}, comment: {}, debug: { 404: "missing" }, report: {},
  plan: {}, apply: { 409: "stale" }, moveUnit: {}, prepare: {}, release: {},
  search: {}, anchors: {}, toured: {}, addCommand: {}, shareCommand: {}, removeCommand: {},
};

/** @param {number} status */
export const answered = (status) => status >= 200 && status < 300;
/** @param {number} [status] */
export const signedOut = (status) => status === 401;
/** @param {number} status */
export const refused = (status) => status >= 400 && status < 500;

/**
 * The why of a status that is not 2xx, for the ask `name`.
 * @param {string} name @param {number} status @returns {Why}
 */
export const meaning = (name, status) => (signedOut(status) ? "sign-in" : status === 0 ? "unanswered" : (MEANS[name] || {})[status] || (refused(status) ? "refused" : "down"));
