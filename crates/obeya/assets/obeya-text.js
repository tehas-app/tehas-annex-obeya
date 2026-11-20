// Obeya's short wording: stage names, ages, a chat's title and kind. Pure.

/** The stages in order, with the names Tasks gives them. */
export const STAGES = [["queue", "Queued"], ["plan", "Planning"], ["build", "Running"], ["review", "In review"], ["stop", "Stopped"], ["ship", "Merged"]];
/** A stage as a status change names it. @type {Record<string, string>} */
export const CHANGE = { queue: "In line", plan: "Planning", build: "Production", review: "Review", stop: "Paused", ship: "Shipped" };
/** @type {Record<string, string>} */
const WORDS = { ship: "finished", build: "in progress", plan: "being planned", queue: "waiting its turn", review: "being reviewed", stop: "paused" };

/** What shows in place of tickets and releases industry cannot give now. */
export const DOWN = "Cannot read the factory now.";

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

/** "0.9" of "0.9 Ripeä Ilves". @param {string | null | undefined} title */
export const minor = (title) => String(title || "").split(" ")[0];

/**
 * The releases' first words: current, the latest release, takes patches;
 * there is none before the first release.
 * @param {string | null | undefined} current
 */
export const currentSays = (current) => (current ? "Current release: " + current + ", which takes patches. " : "No release yet. ");

/** @param {number} b */
export const sizeOf = (b) => (b < 1024 ? b + " B" : b < 1048576 ? Math.round(b / 1024) + " KB" : (b / 1048576).toFixed(1) + " MB");

/** @typedef {{ cid: string, helper: string, title: string | null, kind: string, ticket: number | null, draft: string, filed: number | null, joined?: boolean }} ChatLike */

/** @param {ChatLike} c */
export const chatTitle = (c) => (c.kind !== "wizard" && c.ticket ? "#" + c.ticket + " " : "") + (c.title || "New chat");

/** @param {ChatLike} c @returns {[string, string]} */
export const chatKind = (c) => (c.kind === "epic" ? ["Epic", "obeya-k-epic"] : c.kind === "ticket" ? ["Ticket", "obeya-k-ticket"] : ["New ticket", "obeya-k-wizard"]);

/** @param {ChatLike & { waiting?: boolean }} c */
export function chatState(c) {
  if (c.waiting) return "Waiting on your choice";
  if (c.kind !== "wizard") return c.kind === "epic" ? "About an epic" : "About a ticket";
  return c.filed ? (c.joined ? "Filed into #" : "Filed #") + c.filed : c.draft === "kept" ? "Draft kept" : c.title ? "In progress" : "New chat";
}

/** The issues a draft files: sub-tickets joining an epic have no parent. @param {number | null} epic @param {number} on */
export function fileLabel(epic, on) {
  const n = on + (on && epic ? 0 : 1);
  return n > 1 ? "File " + n + " tickets" : "File the ticket";
}

/** A release's tickets as a bar: finished, in progress, in line, waiting. @param {{ stage: string }[]} ts @returns {[string, number, string][]} */
export function segs(ts) {
  /** @param {string[]} st */
  const by = (st) => ts.filter((t) => st.includes(t.stage)).length;
  return [["obeya-s-ship", by(["ship"]), "finished"], ["obeya-s-build", by(["plan", "build", "review"]), "in progress"],
    ["obeya-s-queue", by(["queue"]), "in line"], ["obeya-s-stop", by(["stop"]), "waiting on someone"]];
}

/**
 * Where to try a change (A22), as the server gives it: only an absolute http
 * or https address, else no link.
 * @param {any} t @returns {{ url: string, host: string } | null}
 */
export function tryIt(t) {
  if (!t || typeof t.url !== "string" || typeof t.host !== "string" || !t.host) return null;
  try { return /^https?:$/.test(new URL(t.url).protocol) ? { url: t.url, host: t.host } : null; } catch { return null; }
}

/** Where a command comes from. @param {any} c @param {string} login */
export const source = (c, login) => (c.builtin ? "built in" : !c.by || c.by === login ? (c.shared ? "yours, shared" : "yours") : "from @" + c.by + (c.cid ? " · chat #" + c.cid : ""));

/** "1st", "2nd", "11th". @param {number} k */
export const ordinal = (k) => k + (k % 10 === 1 && k % 100 !== 11 ? "st" : k % 10 === 2 && k % 100 !== 12 ? "nd" : k % 10 === 3 && k % 100 !== 13 ? "rd" : "th");

/**
 * The repository a ticket's address names: the path's second part, as in
 * host/owner/repository/issues/n. Null when it names none.
 * @param {string | undefined} url
 */
export function repoName(url) {
  try { const p = new URL(url || "").pathname.split("/").filter(Boolean); return p.length >= 2 ? p[1] : null; } catch { return null; }
}
