// What the page's sources answer, read into what the models take. A status
// that means "nothing" or "cannot be read now" is data, not an error
// (tehas kit feeds, `accept`), so a view says so in place and the rest of
// the page goes on. Pure.
import { DOWN } from "./obeya-text.js";

/** @import { Body, ReleasesFed, TicketsFed, ViewFed } from "./obeya-types" */

/** The sentence an answer gives for itself, or DOWN. @param {unknown} body */
export const why = (body) => { const e = /** @type {Body} */ (body)?.error; return typeof e === "string" ? e : DOWN; };

/** An answer that says the factory cannot be read now. @param {unknown} body */
export const unreadable = (body) => ({ down: true, error: why(body) });

/**
 * Industry's 404 for a factory that plans no releases, as Obeya passes it
 * on (`planned: false`): an empty plan with industry's sentence. Any other
 * 404 is unreadable.
 * @param {unknown} body
 */
export const noReleases = (body) => (/** @type {Body} */ (body)?.planned === false ? { none: why(body) } : unreadable(body));

/**
 * Every status from 400 to 599, each read by `fn` from the body: what does
 * not answer 2xx is shown in place, never thrown into an island. A 401 asks for a sign-in all the same (the feed's meta).
 * @param {(body: unknown) => unknown} fn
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
 * cannot be read now or has no list, the releases with the sentence
 * for when they are not there, and `noReleases`, industry's sentence when
 * the factory plans none.
 * @param {TicketsFed | null | undefined} tickets @param {ReleasesFed | null | undefined} releases
 */
export function factory(tickets, releases) {
  const t = tickets && Array.isArray(tickets.tickets) ? tickets.tickets : null;
  const r = releases || { none: "" };
  return {
    tickets: t,
    readable: !!t,
    releases: r.slots ? r : null,
    releasesError: r.slots || r.none ? "" : r.down ? DOWN : r.error || "The releases are not made yet.",
    noReleases: r.none || "",
  };
}

/**
 * A ticket's view as the models take it, or null with `down` when it
 * cannot be read now.
 * @param {ViewFed | null | undefined} v @param {number} n
 */
export const viewOf = (v, n) => (v && !v.down ? { view: { ...v, issue: v.issue || n }, down: false } : { view: null, down: true });

/** @typedef {"missing" | "stale" | "refused" | "too-big" | "down" | "unanswered" | "sign-in"} Why */

/**
 * What a status means for each ask of the page API (obeya-routes.js), past
 * the rule for all: 2xx is an answer, 401 a sign-in, any other 4xx refused,
 * a request that could not be made (status 0) unanswered, the rest down.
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
