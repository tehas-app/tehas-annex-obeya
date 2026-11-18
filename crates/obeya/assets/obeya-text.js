// Obeya's short wording: stage names, ages, a chat's title and kind. Pure.

/** The stages in order, with the names Tasks gives them. */
export const STAGES = [["queue", "Queued"], ["plan", "Planning"], ["build", "Running"], ["review", "In review"], ["stop", "Stopped"], ["ship", "Merged"]];
/** @type {Record<string, string>} */
export const ABOUT = { queue: "Waiting for a free lane", plan: "A plan is being written", build: "Being built right now", review: "Waiting for a person to merge", stop: "Paused, needs a look", ship: "Finished in this release" };
/** A stage as a status change names it. @type {Record<string, string>} */
export const CHANGE = { queue: "In line", plan: "Planning", build: "Production", review: "Review", stop: "Paused", ship: "Shipped" };
/** @type {Record<string, string>} */
const WORDS = { ship: "finished", build: "in progress", plan: "being planned", queue: "waiting its turn", review: "being reviewed", stop: "paused" };

/** @param {string} stage */
export const stageName = (stage) => (STAGES.find(([k]) => k === stage) || ["", stage])[1];

/** How a ticket stands, in a few words. @param {{ stage: string, kind?: string }} t */
export function words(t) {
  if (t.kind === "not_ready") return "waiting for your go-ahead";
  if (t.kind === "question") return "waiting on you";
  return WORDS[t.stage] || "open";
}

/** Milliseconds from a time in seconds or milliseconds. @param {number} at */
export const ms = (at) => (at < 1e11 ? at * 1000 : at);

/** @param {number} at @param {number} now */
export function ago(at, now) {
  const m = Math.round((now - ms(at)) / 60000);
  if (m < 1) return "just now";
  if (m < 60) return m + " min ago";
  if (m < 1440) return Math.round(m / 60) + " h ago";
  const d = Math.round(m / 1440);
  return d + (d === 1 ? " day ago" : " days ago");
}

/** An age for a narrow column: "now", "5m", "3 h", "2 d". @param {number} at @param {number} now */
export function short(at, now) {
  const m = Math.round((now - ms(at)) / 60000);
  return m < 1 ? "now" : m < 60 ? m + "m" : m < 1440 ? Math.round(m / 60) + " h" : Math.round(m / 1440) + " d";
}

/** @param {number} k */
export const ordinal = (k) => k + (k % 10 === 1 && k % 100 !== 11 ? "st" : k % 10 === 2 && k % 100 !== 12 ? "nd" : k % 10 === 3 && k % 100 !== 13 ? "rd" : "th");

/** "0.9" of "0.9 Ripeä Ilves". @param {string | null | undefined} title */
export const minor = (title) => String(title || "").split(" ")[0];

/** @param {number} b */
export const sizeOf = (b) => (b < 1024 ? b + " B" : b < 1048576 ? Math.round(b / 1024) + " KB" : (b / 1048576).toFixed(1) + " MB");

/** @param {string} t @param {number} n */
export const cut = (t, n) => (t.length > n ? t.slice(0, n - 1) + "…" : t);

/** @typedef {{ cid: string, helper: string, title: string | null, kind: string, ticket: number | null, draft: string, filed: number | null }} ChatLike */

/** @param {ChatLike} c */
export const chatTitle = (c) => (c.kind !== "wizard" && c.ticket ? "#" + c.ticket + " " : "") + (c.title || "New chat");

/** @param {ChatLike} c @returns {[string, string]} */
export const chatKind = (c) => (c.kind === "epic" ? ["Epic", "obeya-k-epic"] : c.kind === "ticket" ? ["Ticket", "obeya-k-ticket"] : ["New ticket", "obeya-k-wizard"]);

/** @param {ChatLike & { waiting?: boolean }} c */
export function chatState(c) {
  if (c.waiting) return "Waiting on your choice";
  if (c.kind !== "wizard") return c.kind === "epic" ? "About an epic" : "About a ticket";
  return c.filed ? "Filed #" + c.filed : c.draft === "kept" ? "Draft kept" : c.title ? "In progress" : "New chat";
}

/** A release's tickets as a bar: finished, in progress, in line, waiting. @param {{ stage: string }[]} ts @returns {[string, number, string][]} */
export function segs(ts) {
  /** @param {string[]} st */
  const by = (st) => ts.filter((t) => st.includes(t.stage)).length;
  return [["obeya-s-ship", by(["ship"]), "finished"], ["obeya-s-build", by(["plan", "build", "review"]), "in progress"],
    ["obeya-s-queue", by(["queue"]), "in line"], ["obeya-s-stop", by(["stop"]), "waiting on someone"]];
}
