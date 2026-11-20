// What the page's sources answer, read into what the models take. A status
// that means "nothing" or "cannot be read now" is data, not an error
// (tehas kit feeds, `accept`), so a view says so in place and the rest of
// the page goes on. Pure.
import { DOWN } from "./obeya-text.js";

/** @param {string} text */
const json = (text) => { try { return JSON.parse(text); } catch (_) { return null; } };

/** The sentence an answer gives for itself, or DOWN. @param {any} body */
export const why = (body) => (body && typeof body.error === "string" ? body.error : DOWN);

/** An answer that says the factory cannot be read now. @param {string} text */
export const unreadable = (text) => ({ down: true, error: why(json(text)) });

/**
 * Industry's 404 for a factory that plans no releases, as Obeya passes it
 * on (`planned: false`): an empty plan with industry's sentence. Any other
 * 404 is unreadable.
 * @param {string} text
 */
export function noReleases(text) {
  const b = json(text);
  return b && b.planned === false ? { none: why(b) } : unreadable(text);
}

/** The statuses of /tickets that are data. */
export const TICKETS = { 502: unreadable };
/** The statuses of /releases that are data. */
export const RELEASES = { 404: noReleases, 502: unreadable };
/** The statuses of a ticket's view that are data. */
export const VIEW = { 404: unreadable, 502: unreadable };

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
