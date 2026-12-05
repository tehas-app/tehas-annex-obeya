// The stage words: the stages in order, how each one reads, and the words
// that compare them. Pure.
/** @import { Is } from "./obeya-types" */

/** The stages in order, with the names Tasks gives them. */
export const STAGES = [["idea", "Idea"], ["queue", "Queued"], ["plan", "Blueprint"], ["build", "Running"], ["review", "In review"], ["stop", "Stopped"], ["ship", "Merged"]];
/** A stage as a status change names it. @type {Record<string, string>} */
export const CHANGE = { idea: "Idea", queue: "In line", plan: "Blueprint", build: "Production", review: "Review", stop: "Paused", ship: "Shipped" };
/** @type {Record<string, string>} */
const WORDS = { idea: "not in line yet", ship: "finished", build: "in progress", plan: "being blueprinted", queue: "waiting its turn", review: "being reviewed", stop: "paused" };

/** @param {string} stage */
export const stageName = (stage) => (stage === "other" ? "Other" : (STAGES.find(([k]) => k === stage) || ["", stage])[1]);

/** @param {string} w */
const isWord = (w) => /^[\p{L}\p{N}][\p{L}\p{N} _:.-]{0,39}$/u.test(w);
/**
 * A plugin's phase's name (D32): its label without tehas's prefix, when that
 * is a short word, else null. A ticket in one is frozen, as built.
 * @param {string | undefined} kind
 */
export const phaseName = (kind) => (kind && kind.startsWith("tehas:p-") && isWord(kind.slice(8)) ? kind.slice(8) : null);
/**
 * A stage Obeya does not know (D28): a plugin's phase by its name, or a
 * state word as it came, when it is a short word
 * (decide::state::other_stage's rule), else null: unreadable.
 * @param {{ stage: string | null, kind?: string }} t
 */
export const otherWord = (t) => (t.stage || typeof t.kind !== "string" ? null : phaseName(t.kind) || (isWord(t.kind) ? t.kind : null));
/** The group a ticket is listed in: its stage, or "other" for one Obeya has no stage for. @param {{ stage: string | null }} t */
export const stageKey = (t) => (STAGES.some(([k]) => k === t.stage) ? /** @type {string} */ (t.stage) : "other");
/** A ticket's stage as a list names it: an unknown one by its word. @param {{ stage: string | null, kind?: string }} t */
export const stageNameOf = (t) => (stageKey(t) !== "other" ? stageName(stageKey(t)) : otherWord(t) || "Unreadable");
// The stage words are compared here alone.
/** @type {Is} */
const is = (w) => (s) => s === w;
export const shipped = is("ship");
export const inReview = is("review");
export const planning = is("plan");
/** @param {string} [s] */
export const working = (s) => planning(s) || s === "build";
/** @param {string} s */
export const frozenAs = (s) => (planning(s) ? "planned" : s === "build" ? "built" : "epic");
/** decide::text::text_frozen. @param {number} n @param {string} s the ticket's stage */
export const textFrozen = (n, s) => "#" + n + " is frozen while " + { planned: "its blueprint is drawn", built: "it is being built", epic: "its epic is being worked on" }[frozenAs(s)] + ", so its text stays as it is until that ends.";

/** How a ticket stands, in a few words. @param {{ stage: string | null, kind?: string, unread?: boolean }} t */
export function words(t) {
  if (t.unread) return "unreadable";
  if (t.kind === "not_ready") return "waiting for your go-ahead";
  if (t.kind === "question") return "waiting on you";
  const w = otherWord(t);
  return (t.stage && WORDS[t.stage]) || (w ? "at " + w : "open");
}
