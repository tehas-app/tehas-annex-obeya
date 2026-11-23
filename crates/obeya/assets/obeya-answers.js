// What the page's sources answer, read into what the models take. A status
// that means "nothing" or "cannot be read now" is data, not an error
// (tehas kit feeds, `accept`), so a view says so in place and the rest of
// the page goes on. Pure.
import { DOWN } from "./obeya-text.js";

/**
 * The board, as the server passes it on once it has read it (src/answers.rs,
 * `Releases`). Its release presses are left as they came: the board's model
 * reads them (soundOffer), as a press is never taken as on.
 * @typedef {{ issue?: number | null, epic?: number | null }} Pin
 * @typedef {{ issue: number, title: string, stage: string, urgent: boolean, chosen: boolean }} BoardTicket
 * @typedef {{ pin: Pin, title: string, fixed: boolean, frozen: boolean, urgent: boolean, pinned: boolean, tickets: BoardTicket[] }} Unit
 * @typedef {{ slot: string, number: number | null, title: string | null, version: string | null, open: number, cap: number | null, units: Unit[] }} Slot
 * @typedef {{ slots: Slot[], basis: string, release?: unknown }} Releases
 * An Auto release plan (src/answers.rs, `Planned`): the board it makes and how much moves.
 * @typedef {{ pin: Pin, tickets: { issue: number, stage: string, urgent: boolean }[] }} PlanUnit
 * @typedef {{ plan: { board: { current: PlanUnit[], next: PlanUnit[], backlog: PlanUnit[] }, moves: unknown[], basis: string }, moved: number, urgent: number }} Planned
 */

/** The sentence an answer gives for itself, or DOWN. @param {any} body */
export const why = (body) => (body && typeof body.error === "string" ? body.error : DOWN);

/** An answer that says the factory cannot be read now. @param {unknown} body */
export const unreadable = (body) => ({ down: true, error: why(body) });

/**
 * Industry's 404 for a factory that plans no releases, as Obeya passes it
 * on (`planned: false`): an empty plan with industry's sentence. Any other
 * 404 is unreadable.
 * @param {unknown} body
 */
export const noReleases = (body) => (/** @type {{ planned?: unknown } | null} */ (body)?.planned === false ? { none: why(body) } : unreadable(body));

/**
 * Every status from 400 to 599, each read by `fn` from the body: what does
 * not answer 2xx is shown in place, as the page did before the feeds, never
 * thrown into an island. A 401 asks for a sign-in all the same (the feed's meta).
 * @param {(body: any) => any} fn
 */
const failing = (fn) => Object.fromEntries(Array.from({ length: 200 }, (_, i) => [400 + i, fn]));

/** The statuses of /state that are data: a 401 is a sign-in, the rest the server's sentence. */
export const STATE = { ...failing(unreadable), 401: () => ({ down: true, signIn: true }) };
/** The statuses of /tickets that are data. */
export const TICKETS = failing(unreadable);
/** The statuses of /releases that are data. */
export const RELEASES = { ...failing(unreadable), 404: noReleases };
/** The statuses of a ticket's view that are data. */
export const VIEW = failing(unreadable);

/**
 * What the models take from the answers of /tickets and /releases:
 * `tickets` null while none were read, `readable` false when the factory
 * cannot be read now, the releases with the sentence for when they are
 * not there, and `noReleases`, industry's sentence when the factory plans
 * none: an empty plan, not a factory that cannot be read.
 * @param {any} tickets @param {any} releases
 */
export function factory(tickets, releases) {
  const t = tickets && !tickets.down ? tickets.tickets || [] : null;
  const r = releases || {};
  return {
    tickets: t,
    readable: !!tickets && !tickets.down,
    releases: r.slots ? r : null,
    releasesError: r.slots || r.none ? "" : r.down ? DOWN : r.error || "The releases are not made yet.",
    noReleases: r.none || "",
  };
}

/**
 * A ticket's view as the models take it, or null with `down` when it
 * cannot be read now.
 * @param {any} v @param {number} n
 */
export const viewOf = (v, n) => (v && !v.down ? { view: { ...v, issue: v.issue || n }, down: false } : { view: null, down: true });

/** @typedef {"missing" | "stale" | "refused" | "too-big" | "down" | "unanswered" | "sign-in"} Why */

/**
 * What a status means for each ask of the page API (obeya-routes.js), past
 * the rule for all: 2xx is an answer, 401 a sign-in, any other 4xx refused,
 * a request that could not be made (status 0) unanswered, the rest down.
 * Each row is what the callers tell apart today.
 * @type {Record<string, Record<number, Why>>}
 */
export const MEANS = {
  signIn: {}, signOut: {}, clearHistory: {},
  newChat: {}, chat: { 404: "missing" }, removeChat: { 409: "refused" }, say: { 409: "stale" }, choose: {}, pressLine: {}, draft: {},
  fileDraft: {}, keepDraft: {}, pin: { 409: "refused" }, markRead: {}, upload: { 404: "refused", 413: "too-big" },
  ticketChat: { 404: "missing" }, sessionPage: { 404: "missing" }, act: {}, comment: {}, debug: { 404: "missing" }, report: {},
  plan: {}, apply: { 409: "stale" }, moveUnit: {}, prepare: {}, release: {},
  search: {}, anchors: {}, toured: {}, addCommand: {}, shareCommand: {}, removeCommand: {},
};

/**
 * The why of a status that is not 2xx, for the ask `name`.
 * @param {string} name @param {number} status @returns {Why}
 */
export const meaning = (name, status) => (status === 401 ? "sign-in" : status === 0 ? "unanswered" : (MEANS[name] || {})[status] || (status >= 400 && status < 500 ? "refused" : "down"));
