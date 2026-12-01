// Obeya's short wording: stage names, ages, a chat's title and kind. Pure.
/** @import { AnswerWord, ChatLike, Command, Entry, Is, IsKind, Ticket, TicketView, Tried, TryAt, ViewAction } from "./obeya-types" */

/** The stages in order, with the names Tasks gives them. */
export const STAGES = [["idea", "Idea"], ["queue", "Queued"], ["plan", "Blueprint"], ["build", "Running"], ["review", "In review"], ["stop", "Stopped"], ["ship", "Merged"]];
/** A stage as a status change names it. @type {Record<string, string>} */
export const CHANGE = { idea: "Idea", queue: "In line", plan: "Blueprint", build: "Production", review: "Review", stop: "Paused", ship: "Shipped" };
/** @type {Record<string, string>} */
const WORDS = { idea: "not in line yet", ship: "finished", build: "in progress", plan: "being blueprinted", queue: "waiting its turn", review: "being reviewed", stop: "paused" };

/** The ways to close a ticket (D15): the tracker's word, the dialog's label, and how it reads after "closed as". */
export const CLOSE_AS = [["completed", "Done", "done"], ["not_planned", "Not planned", "not planned"], ["duplicate", "Duplicate", "a duplicate"]];
/**
 * The ways industry lists a close as taking, or null when the list does not
 * read: a close is never offered on a guess.
 * @param {ViewAction | null | undefined} a an action of industry's view
 * @returns {string[] | null}
 */
export function closeReasons(a) {
  const r = a && Array.isArray(a.reasons) ? a.reasons : null;
  return r && r.length && new Set(r).size === r.length && r.every((/** @type {unknown} */ x) => CLOSE_AS.some(([k]) => k === x)) ? r : null;
}

/**
 * How a closing entry reads: the pill's words, which name how when industry
 * says, and how it reads after "closed as". A way industry does not name is
 * not guessed.
 * @param {Entry} e a logbook entry of kind "closed"
 */
export function closeWordsOf(e) {
  const as = CLOSE_AS.find(([k]) => k === e.reason);
  return { says: "Closed" + (as ? " (" + as[1].toLowerCase() + ")" : ""), as: as ? as[2] : "" };
}

/**
 * A ticket's closing, or null: only while the view says it is closed, and
 * from its last closing no reopening followed.
 * @param {TicketView | null} v industry's view of the ticket, or null
 */
export function closedOf(v) {
  if (!v || !(shipped(v.stage) || (v.state && v.state.kind === "done"))) return null;
  const e = [...v.log].reverse().find((x) => x && (closed(x) || reopened(x)));
  return e && closed(e) ? closeWordsOf(e) : null;
}

/**
 * A closed ticket's stages: none is current, none has a place in line or a
 * fact, and none is ticked, Shipped least of all: closing is not shipping.
 * @param {{ key: string, name: string, mark: string, small: string }[]} list
 */
export const closedStages = (list) => list.map((x) => ({ key: x.key, name: x.name.replace(/, paused$/, ""), mark: "todo", small: "" }));

/** What shows in place of tickets and releases industry cannot give now. */
export const DOWN = "Cannot read the factory now.";
export const PULLS_UNREAD = "The pull requests cannot be read now.";
export const PLACES_UNREAD = "The releases cannot be read now.";
/** The server's sentences the page says too, held equal by test/words.test.mjs. */
export const NAME_RULE = "Use lowercase letters, digits and dashes, and a name not built in.";
export const NEEDS_DUPLICATE = "Name the ticket it duplicates.";
export const NOTHING_NEEDS = "Nothing needs you right now.";
export const SEARCH_UNREAD = "Search cannot be read just now.";
export const NOT_HERE = "This chat is not here.";
/** The topic's heading: NOT_HERE without its final period. */
export const NOT_HERE_HEADING = "This chat is not here";
/** Why frozen work stays put, said at the session view's foot too. */
export const NEVER_PULLED = "Work in progress is never pulled from the production line.";
/** A failed read is PLACES_UNREAD; the server's own sentence stays. @param {string} [e] */
export const releasesSaid = (e) => (e === DOWN ? PLACES_UNREAD : e || "");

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
// The stage, slot and press words are compared here alone.
/** @type {Is} */
const is = (w) => (s) => s === w;
/** @type {IsKind} */
const kind = (k) => (a) => a.kind === k;
export const shipped = is("ship");
export const inReview = is("review");
export const planning = is("plan");
/** @param {string} [s] */
export const working = (s) => planning(s) || s === "build";
/** @param {string} s */
export const frozenAs = (s) => (planning(s) ? "planned" : s === "build" ? "built" : "epic");
/** decide::text::text_frozen. @param {number} n @param {string} s the ticket's stage */
export const textFrozen = (n, s) => "#" + n + " is frozen while " + { planned: "its blueprint is drawn", built: "it is being built", epic: "its epic is being worked on" }[frozenAs(s)] + ", so its text stays as it is until that ends.";
export const isCurrent = is("current");
export const isNext = is("next");
export const closing = kind("close");
export const holding = kind("hold");
export const replying = kind("reply");
// A logbook entry's kinds.
export const opened = kind("opened");
export const closed = kind("closed");
const reopened = kind("reopened");
/** A press that asks for words first. @param {{ kind: string }} a */
export const asks = (a) => holding(a) || replying(a) || closing(a);

/** How a ticket stands, in a few words. @param {{ stage: string | null, kind?: string, unread?: boolean }} t */
export function words(t) {
  if (t.unread) return "unreadable";
  if (t.kind === "not_ready") return "waiting for your go-ahead";
  if (t.kind === "question") return "waiting on you";
  const w = otherWord(t);
  return (t.stage && WORDS[t.stage]) || (w ? "at " + w : "open");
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

/** A chat that shapes a new ticket, not yet about one. @param {{ kind: string }} c */
export const isWizard = (c) => c.kind === "wizard";

/** A chat about an epic. @param {{ kind: string }} c */
export const isEpic = (c) => c.kind === "epic";

/** A chat about one ticket, not an epic. @param {{ kind: string }} c */
export const aboutTicket = (c) => c.kind === "ticket";

/** A draft to fix, not to build. The word is the core's DraftKind's, held
 * equal in test/words.test.mjs; the page reads a draft's kind only here.
 * @param {{ kind: string }} d */
export const isProblem = (d) => d.kind === "problem";

/** A chat no longer listed reads as a new one. @param {ChatLike | undefined} c */
export const chatTitle = (c) => (c && !isWizard(c) && c.ticket ? "#" + c.ticket + " " : "") + ((c && c.title) || "New chat");

/** @param {ChatLike} c @returns {[string, string]} */
export const chatKind = (c) => (isEpic(c) ? ["Epic", "obeya-k-epic"] : aboutTicket(c) ? ["Ticket", "obeya-k-ticket"] : ["New ticket", "obeya-k-wizard"]);

/** @param {ChatLike & { waiting?: boolean }} c */
export function chatState(c) {
  if (c.waiting) return "Waiting on your choice";
  if (!isWizard(c)) return isEpic(c) ? "About an epic" : "About a ticket";
  return c.filed ? (c.joined ? "Filed into #" : "Filed #") + c.filed : c.draft === "kept" ? "Draft kept" : c.title ? "In progress" : "New chat";
}

/** The issues a draft files: sub-tickets joining an epic have no parent. @param {number | null} epic @param {number} on */
export function fileLabel(epic, on) {
  const n = on + (on && epic ? 0 : 1);
  return n > 1 ? "File " + n + " tickets" : "File the ticket";
}

/** "Shaped with <labels>" for what a plugin shaped (D14), or null. @param {unknown} labels */
export const shapedWith = (labels) => (Array.isArray(labels) && labels.length ? "Shaped with " + labels.join(", ") : null);

/** A release's tickets as a bar: finished, in progress, in line, waiting. @param {{ stage: string }[]} ts @returns {[string, number, string][]} */
export function segs(ts) {
  /** @param {string[]} st */
  const by = (st) => ts.filter((t) => st.includes(t.stage)).length;
  return [["obeya-s-ship", by(["ship"]), "finished"], ["obeya-s-build", by(["plan", "build", "review"]), "in progress"],
    ["obeya-s-queue", by(["queue"]), "in line"], ["obeya-s-stop", by(["stop", "idea"]), "waiting on someone"]];
}

/**
 * Where to try a change (A22): only an absolute http or https address,
 * else no link.
 * @param {Tried} t @returns {TryAt | null}
 */
export function tryIt(t) {
  if (!t || typeof t.url !== "string" || typeof t.host !== "string" || !t.host) return null;
  try { return /^https?:$/.test(new URL(t.url).protocol) ? { url: t.url, host: t.host } : null; } catch { return null; }
}

/** Where a command comes from. @param {Command} c @param {string} login */
export const source = (c, login) => (c.builtin ? "built in" : !c.by || c.by === login ? (c.shared ? "yours, shared" : "yours") : "from @" + c.by);

/**
 * The repository a ticket's address names: the path's second part, as in
 * host/owner/repository/issues/n. Null when it names none.
 * @param {string | undefined} url
 */
export function repoName(url) {
  try { const p = new URL(url || "").pathname.split("/").filter(Boolean); return p.length >= 2 ? p[1] : null; } catch { return null; }
}

/** What the current release takes, said where an epic is held over it (D8). */
export const PATCHES_ONLY = "The current release takes bugs and chores only.";

/**
 * Why tickets of an epic are left out of its blueprint, as one sentence's words
 * ("1 is already further along and 2 are finished"), or "" for none.
 * @param {{ further: number, finished: number, held: number, frozen: number, unread: number }} c
 */
export function leftOut(c) {
  /** @param {number} k @param {string} what */
  const be = (k, what) => (k ? [k + (k === 1 ? " is " : " are ") + what] : []);
  const bits = [...be(c.further, "already further along"), ...be(c.finished, "finished"), ...be(c.held, "on hold"), ...be(c.frozen, "frozen while the epic is worked on"), ...be(c.unread, "not readable now")];
  return bits.length < 2 ? bits.join("") : bits.slice(0, -1).join(", ") + " and " + bits[bits.length - 1];
}

/**
 * An epic's Ask for a blueprint (D9): its tickets not started, in the epic's
 * order, and why the others are left out. Not started is in line, not
 * frozen, not held and not finished. A ticket that cannot be read is left
 * out and said so, never guessed. `why` says why there is nothing to ask.
 * @param {{ n: number, parts: number[] }} epic @param {(n: number) => Ticket | null} of a ticket by its number
 * @returns {{ parts: number[], left: string, why: string | null }}
 */
export function planOf(epic, of) {
  const c = { further: 0, finished: 0, held: 0, frozen: 0, unread: 0 }, all = epic.parts || [];
  /** @type {number[]} */
  const parts = [];
  for (const k of all) {
    const t = of(k);
    if (!t || t.unread) c.unread++;
    else if (shipped(t.stage)) c.finished++;
    else if (t.stage !== "queue") c.further++;
    else if (t.hold) c.held++;
    // A ticket frozen only by its epic's work still waits in line: it is asked too (D9).
    else parts.push(k);
  }
  const left = leftOut(c);
  return { parts, left, why: parts.length ? null : !all.length ? "Epic #" + epic.n + " has no tickets yet."
    : "No ticket of epic #" + epic.n + " waits for a blueprint" + (left ? ": " + left : "") + "." };
}

/**
 * What an epic's Ask for a blueprint says once sent: how many were asked, why
 * the others were left out, and each that industry refused, in its words.
 * @param {number} n the epic @param {number} asked @param {string} left leftOut's words @param {{ n: number, why: string }[]} refused
 */
export function planSaid(n, asked, left, refused) {
  return [asked ? "Asked for a blueprint for " + asked + (asked === 1 ? " ticket" : " tickets") + " of epic #" + n + "." : "No blueprint was asked for on epic #" + n + ".",
    left ? left + "." : "", ...refused.map((r) => "#" + r.n + " was refused: " + r.why)].filter(Boolean).join(" ");
}

/** A ticket's presses by kind, as their buttons read. @type {Record<string, string>} */
export const PRESS = { retry: "Try again", start: "Approve", top: "Move to the front", hold: "Hold", release: "Lift the hold", plan: "Ask for a blueprint", refine: "Refine", reply: "Reply to the planner", close: "Close ticket" };
/** The presses the frozen rule rules out (A13, D5): a hold and its lifting. */
const FROZEN_OFF = ["hold", "release"];
/** What a press the factory has not acted on yet reads on its own button (D16). */
export const SENT = "Sent, waiting for the factory";

/** An answer's word Obeya can send, as Choice::of reads it. @param {unknown} w */
const sendable = (w) => w === "update" || w === "end" || /^option:[1-9]\d{0,9}$/.test(String(w)) && +String(w).slice(7) < 2 ** 32;

/** An answer that reads. @param {unknown} a @returns {a is AnswerWord} */
const readsAnswer = (a) => !!a && typeof a === "object" && "label" in a && typeof a.label === "string" && "choice" in a && sendable(a.choice);

/** What a press names when it says what was sent. @param {string} kind @param {string | null} [label] */
const sentWhat = (kind, label) => (kind === "answer" ? (label ? "the answer “" + label + "”" : "your answer") : kind === "reply" ? "your reply to the planner" : PRESS[kind] || "the press");

/**
 * A ticket's presses from industry's view, under the chat's box and in its
 * view: industry's own by its enabled flag, a hold and its lifting off while
 * frozen; the answers by label, each with its word (D26); and the press the
 * factory has not acted on (D16), SENT and off until it acts. A stale one is
 * on again, and says so.
 * @param {TicketView} v the view @param {number} n @param {boolean} frozen @param {Record<string, boolean>} busy
 */
export function ticketPresses(v, n, frozen, busy) {
  const p = v.sent, waits = !!p && !p.stale;
  // Close (D15) is offered only with the ways industry lists, all known.
  const actions = (v.actions || []).filter((a) => PRESS[a.kind] && (!closing(a) || closeReasons(a))).map((a) => {
    const sent = waits && p.kind === a.kind;
    return { kind: a.kind, label: sent ? SENT : PRESS[a.kind], primary: a.kind === "retry" || a.kind === "start", sent,
      enabled: !sent && a.enabled !== false && !(frozen && FROZEN_OFF.includes(a.kind)), why: sent ? null : a.why || null, busy: !!busy["act:" + n + ":" + a.kind],
      reasons: closing(a) ? closeReasons(a) : null };
  });
  const q = v.answers, answers = (q || []).filter(readsAnswer);
  const w = p && p.kind === "answer" && answers.find((a) => a.choice === p.choice), label = w ? w.label : null;
  const question = q ? answers.map((a) => {
    const sent = waits && label === a.label;
    return { label: sent ? SENT : a.label, choice: a.label, sent, busy: !!busy["act:" + n + ":answer:" + a.label], why: sent ? null : v.answersWhy };
  }) : null;
  return { actions, question, stale: p && p.stale ? "The factory has not acted on " + sentWhat(p.kind, label) + " yet. It can be sent again." : null };
}
