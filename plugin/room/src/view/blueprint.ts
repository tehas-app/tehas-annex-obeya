// The blueprint's question (D16, D26) (U7b): the planner's question on a
// ticket offers its answers, each sent by its word, and Reply to the
// planner, which posts the person's own words on the ticket. A press
// waits for the factory's next look: until then its button reads that it
// is sent and is off, the other answer stays on and replaces it, and a
// press the factory has not acted on for long is said so and is on again.
// The annex makes every press and says what came of it in the chat; the
// view sends the press once, shows it busy, and draws what the annex says
// (hard rule 4).
//
// The presses sit in the actions row under the box and in the ticket
// view's pin, which another part draws (U5). That part asks for them with
// a document event (QUESTION_ASK), so neither imports the other, and says
// so when nobody answers (QUESTION_ABSENT). Reply to the planner asks for
// the words in the page's dialog first (askReply). A status line in the
// chat names the stage it left and the one it reached, with the factory's
// own words for where it stands (the turn the person's reply started is
// said in that line's text).
//
// Everything this part starts ends with its mount: its listener, the reply
// form it opened, and the answer of a press or a read still on its way,
// which then touches nothing. It ends with its page too: once the page's
// window is closed or holds another document, as when the kit tears a page
// down without ending the part, nothing is read again and no answer that
// lands touches anything, and every wait runs on that window's own timers.
// A press made while another on the same ticket is on its way waits for
// it, and is not sent once the part has ended. The same press made again
// while it is on its way, from any drawing of the question, is not sent
// again: it reads busy and takes the first one's answer. Once the annex
// takes a press, every drawing of the ticket's question is drawn from its
// answer, and the press is not sent again from any drawing, old or new.
//
// Every read of the ticket view takes a number when it starts, from one
// counter for the page that never starts again, not even when the part is
// mounted again (ticketRead, or the QUESTION_READ event), and gives
// it with the view it read. When a press is taken, the part remembers the
// number of the next read to start after the act answer arrived: its
// release floor. A taken press is let go only by a view from a read
// numbered at or above that floor which shows no pending question, or a
// pending question that is not this press; such a view that says this
// press waited long lets it go too, as it may be sent again. A view from a
// read below the floor, or with no number, never lets it go and never draws
// it on, whatever its pending or logbook. If the act answer has no view, or
// shows no pending question, the part starts one read at once after it.
// That read is tried again, each time later, while the press is held and
// it fails: no answer in time, a refusal that may pass, or no view in it.
// A refusal that lasts, as for a ticket that is gone, is not tried again.
// The read lets the press go on the same terms as any numbered read: the
// factory acted by then, another press waits, or this one waited long. If
// it still shows this press waiting, only a later numbered read lets it
// go, so while no other reader numbers its reads the press reads as sent
// until another press is taken on the ticket or the part ends, which let
// it go too. The annex's refusal that a press is sent already stays as the
// backstop: the press is taken as sent and reads so, never as a failure. A
// reply's new words it refused so stay in the open form, which says they
// were not sent.
import type { ChatLine } from "./chat.js";
import type { Answer, ViewCtx } from "./types.js";
import { createRoot, html } from "./solid.js";
import { DOWN } from "./text.js";
import { ASK_MS } from "./source.js";

// ---- Words ----

/** What a press the factory has not acted on yet reads on its own button. */
export const SENT = "Sent, waiting for the factory";
export const REPLY = "Reply to the planner";
/** The most characters a reply to the planner has, as the annex takes it. */
export const REPLY_MAX = 4000;
export const REPLY_LENGTH = "A reply to the planner is 1 to " + REPLY_MAX + " characters.";
/** What a reply form says when a reply on its ticket is still on its way. */
export const REPLY_ON_ITS_WAY = "Your reply to the planner is on its way. Wait for its answer before you send another.";
/** What a reply form says when a reply on its ticket was taken and waits for the factory. */
export const REPLY_WAITS = "Your reply to the planner is sent and waits for the factory.";
/** What a reply form says after the annex's own words when it refused new words because a reply already waits. */
export const REPLY_NOT_SENT = "Your new words were not sent. Send them once the factory has acted on the reply that waits.";
/** The document event the actions row asks for a ticket's question presses with. */
export const QUESTION_ASK = "room:question-presses";
/** The document event a reader of the ticket view sends when its read starts: its detail's read is set to the read's number. */
export const QUESTION_READ = "room:question-read";
/** The document event this part sends once a press is taken, so the rows read the ticket again. */
export const QUESTION_SENT = "room:question-sent";
/** What a row says when the ticket has a question and nobody answers with its presses. */
export const QUESTION_ABSENT = "The blueprint's question is not there.";

// ---- Pure parts (no DOM, no clock, no network) ----

/** One press of the question: an answer by its label, or the reply. */
export interface QuestionPress {
  kind: "answer" | "reply";
  /** The label the annex takes an answer by; empty for the reply. */
  choice: string;
  label: string;
  sent: boolean;
  enabled: boolean;
  why: string | null;
}

/** A ticket's question as its presses show it, and a press the factory has not acted on for long. */
export interface Question {
  presses: QuestionPress[];
  stale: string | null;
  /** The press that waits for the factory, by its kind and label, when it was made, and whether it waited long. */
  waits: { kind: "answer" | "reply"; choice: string; at: unknown; stale: boolean } | null;
}

/** What a press names when it says what was sent. @param {string} kind @param {string | null} label */
export function sentWhat(kind: string, label: string | null): string {
  return kind === "answer" ? (label ? "the answer “" + label + "”" : "your answer") : "your reply to the planner";
}

/** A press the factory has not acted on for long, said so. @param {string} kind @param {string | null} label */
export function staleSaid(kind: string, label: string | null): string {
  return "The factory has not acted on " + sentWhat(kind, label) + " yet. It can be sent again.";
}

/** A short string, or null. @param {unknown} x */
const str = (x: unknown): string | null => (typeof x === "string" ? x : null);

/**
 * A ticket's question from its view, as the annex gave it: each answer by
 * its label, and Reply to the planner where the annex offers it. The press
 * that waits for the factory reads SENT and is off; a stale one is on
 * again and said. A view with no question gives none.
 * @param {unknown} view
 */
export function questionOf(view: unknown): Question | null {
  if (!view || typeof view !== "object") return null;
  const v = view as Record<string, unknown>;
  const q = v.question && typeof v.question === "object" ? (v.question as Record<string, unknown>) : null;
  const acts = Array.isArray(v.actions) ? (v.actions as Record<string, unknown>[]) : [];
  const reply = acts.find((a) => a && a.kind === "reply");
  if (!q && !reply) return null;
  const p = v.pending && typeof v.pending === "object" ? (v.pending as Record<string, unknown>) : null;
  const waits = !!p && p.stale !== true;
  const answers = (q && Array.isArray(q.answers) ? (q.answers as Record<string, unknown>[]) : [])
    .map((a) => (a && typeof a === "object" ? { label: str(a.label), word: str(a.choice) } : { label: null, word: null }))
    .filter((a): a is { label: string; word: string | null } => !!a.label);
  const why = q ? str(q.why) : null;
  const waiting = p && p.kind === "answer" ? answers.find((a) => a.word !== null && a.word === p.choice) : undefined;
  const presses: QuestionPress[] = answers.map((a) => {
    const sent = waits && waiting === a;
    return { kind: "answer", choice: a.label, label: sent ? SENT : a.label, sent, enabled: !sent && !why, why: sent ? null : why };
  });
  if (reply) {
    const sent = waits && !!p && p.kind === "reply";
    presses.push({ kind: "reply", choice: "", label: sent ? SENT : REPLY, sent, enabled: !sent && reply.enabled !== false, why: sent ? null : str(reply.why) });
  }
  const stale = p && p.stale === true && (p.kind === "answer" || p.kind === "reply") ? staleSaid(p.kind, waiting ? waiting.label : null) : null;
  const at = p ? p.at : undefined;
  const said = !!p && p.stale === true;
  const waitsFor = p && p.kind === "reply" ? { kind: "reply" as const, choice: "", at, stale: said } : waiting ? { kind: "answer" as const, choice: waiting.label, at, stale: said } : null;
  return { presses, stale, waits: waitsFor };
}

/**
 * Why the words of a reply are not sent, said in the form, or null when
 * they may go. Words of nothing but spaces are not sent and say nothing.
 * @param {string} text the words, trimmed
 */
export function replyRefused(text: string): string | null {
  // Counted in characters, as the annex counts them, not in UTF-16 units.
  let count = 0;
  for (const _ of text) if (++count > REPLY_MAX) return REPLY_LENGTH;
  return null;
}

/** A stage as a status line names it, when the annex gives no name. */
const CHANGE: Record<string, string> = { idea: "Idea", queue: "In line", plan: "Blueprint", build: "Production", review: "Review", stop: "Paused", ship: "Shipped" };
/** The look of each stage a status line reaches, by the prototype's names. */
const STAGE_CLASS: Record<string, string> = {
  idea: "obeya-change obeya-s-idea",
  queue: "obeya-change obeya-s-queue",
  plan: "obeya-change obeya-s-plan",
  build: "obeya-change obeya-s-build",
  review: "obeya-change obeya-s-review",
  stop: "obeya-change obeya-s-stop",
  ship: "obeya-change obeya-s-ship",
};

/** A status change as its chip shows it. */
export interface StatusChip {
  cls: string;
  from: string;
  to: string;
  says: string | null;
}

/**
 * A status line's change, each end named as the annex names it and where
 * it stands in the factory's own words; null when it does not read, and
 * the line is drawn as its text.
 * @param {unknown} s
 */
export function statusOf(s: unknown): StatusChip | null {
  if (!s || typeof s !== "object") return null;
  const x = s as Record<string, unknown>;
  const own = (o: Record<string, string>, k: string): string | undefined => (Object.hasOwn(o, k) ? o[k] : undefined);
  const name = (n: unknown, k: unknown): string | null => str(n) || (typeof k === "string" ? (own(CHANGE, k) ?? k) : null);
  const from = name(x.fromName, x.from);
  const to = name(x.toName, x.to);
  if (!from || !to) return null;
  return { cls: (typeof x.to === "string" && own(STAGE_CLASS, x.to)) || "obeya-change", from, to, says: str(x.says) || null };
}

/** Where to try a change that is ready to merge (A22). */
export interface TryIt {
  url: string;
  host: string;
}

/**
 * Where a status line says the change can be tried: only for a change
 * that reached review, and only an absolute http or https address, shown
 * by the host it opens, whatever host the annex names; null otherwise.
 * @param {unknown} s
 */
export function tryOf(s: unknown): TryIt | null {
  if (!s || typeof s !== "object") return null;
  const x = s as Record<string, unknown>;
  const t = x.try && typeof x.try === "object" ? (x.try as Record<string, unknown>) : null;
  if (x.to !== "review" || !t || typeof t.url !== "string") return null;
  let u: URL;
  try {
    u = new URL(t.url);
  } catch {
    return null;
  }
  if (u.protocol !== "http:" && u.protocol !== "https:") return null;
  return { url: u.href, host: u.host };
}

// ---- Sending ----

/** A press on its way: its answer, or null when it was not sent because the part ended. */
interface Way {
  n: number;
  kind: string;
  p: Promise<Answer | null>;
  /** Whether the part the press was made in is still mounted. */
  owner: () => boolean;
  /** Whether a drawing already said its refusal or what follows it. */
  said: boolean;
}
/** The last press on its way, by ticket: a second press waits for the first. */
const onTheWay = new Map<number, Way>();
/** Every press on its way, by ticket and what it sends: the same press is never sent twice. */
const sending = new Map<string, Way>();
/** The key of a press by its ticket and what it sends. @param {number} n @param {object} body */
const keyOf = (n: number, body: { kind: string; choice?: string; text?: string }): string => n + " " + JSON.stringify([body.kind, body.choice ?? null, body.text ?? null]);
/** The key of a press as the question offers it: an answer by its label, and any reply. @param {string} kind @param {string} choice */
const pressKey = (kind: string, choice: string): string => (kind === "reply" ? "reply" : "answer " + choice);

/**
 * Whether this drawing says what came of a press: the drawing that made it
 * while its part is mounted, or else the first mounted drawing that joined
 * it. Only one drawing says it.
 * @param {Way} way @param {boolean} own @param {() => boolean} live
 */
function speaks(way: Way, own: boolean, live: () => boolean): boolean {
  if (way.said || !live() || !(own || !way.owner())) return false;
  way.said = true;
  return true;
}

/** The same press on its way, if any. @param {number} n @param {object} body */
function wayOf(n: number, body: { kind: string; choice?: string; text?: string }): Way | undefined {
  return sending.get(keyOf(n, body));
}

/** Whether a reply on ticket `n` is on its way. @param {number} n */
function replyWay(n: number): Way | undefined {
  for (const w of sending.values()) if (w.n === n && w.kind === "reply") return w;
  return undefined;
}

/** The ticket's view an answer carries, if any. @param {Answer} a */
const viewOf = (a: Answer): unknown => (a.body && typeof a.body === "object" ? (a.body as { view?: unknown }).view : undefined);

/** The annex's own words of a refusal, or the unread sentence. @param {Answer} a */
function refusal(a: Answer): string {
  const b = a.body as { error?: unknown } | null;
  return a.status !== 0 && b && typeof b.error === "string" && b.error ? b.error : DOWN;
}

/** How the annex's refusal of a press it already waits on begins (D16). */
export const SENT_ALREADY = "That is sent already.";

/**
 * Whether the annex refused a press because the same press already waits
 * for the factory: the backstop behind the release floor, shown as sent,
 * never as a failure.
 * @param {Answer} a
 */
function sentAlready(a: Answer): boolean {
  const b = a.body as { error?: unknown } | null;
  return a.status !== 0 && !!b && typeof b.error === "string" && b.error.startsWith(SENT_ALREADY);
}

/** A drawing of a ticket's question: drawn anew from a view, or its press marked as sent. */
interface Drawing {
  n: number;
  /** Draws the presses from a view and the number of the read that gave it; false when none is on the page to draw in, or the view has no question to draw. */
  redraw: (v: unknown, read: number) => boolean;
  /** Marks the press by its key as sent and off. */
  mark: (key: string) => void;
  /** Whether any of it is on the page. */
  onPage: () => boolean;
}

/** A press the annex took on a ticket, the view it answered with, and its release floor. */
interface Took {
  key: string;
  view: unknown;
  /** The number of the next read to start after the act answer arrived: only a view from a read numbered at or above it lets the press go. */
  floor: number;
}

/** The part as mounted: its page, whether it is still mounted with its page up, what ends with it, its drawings, the last press taken on each ticket, and its read counter. */
interface Mount {
  ctx: ViewCtx;
  live: () => boolean;
  ends: Set<() => void>;
  drawings: Set<Drawing>;
  took: Map<number, Took>;
  /** The drawings made in this turn, not yet put on the page by their caller. */
  young: Set<Drawing>;
}
let here: Mount | null = null;

/**
 * The window of the page `d` while the page is up; null once it is gone:
 * its window closed, or holding another document.
 * @param {Document} d
 */
function pageOf(d: Document): (Window & typeof globalThis) | null {
  const W = d.defaultView as (Window & typeof globalThis) | null;
  return W && !W.closed && W.document === d ? W : null;
}
/** The number the next read of the ticket view to start takes: one counter for the page, never reset, so a read numbered under an earlier mount is below the floor of every press taken since. */
let nextRead = 1;

/** The mounted part on `ctx`, or null. @param {ViewCtx} ctx */
const mountOn = (ctx: ViewCtx): Mount | null => (here && here.ctx === ctx && here.live() ? here : null);

/**
 * The number a read of the ticket view takes when it starts, from the one
 * counter of the page, while the part is mounted on `ctx`; 0 when none
 * is mounted, which is below every release floor. A reader calls it as its
 * read starts and gives the number with the view it read (questionPresses,
 * QUESTION_ASK).
 * @param {ViewCtx} ctx
 */
export function ticketRead(ctx: ViewCtx): number {
  const m = mountOn(ctx);
  return m ? nextRead++ : 0;
}

/** A read's number as a reader gave it, or 0 (no number). @param {unknown} x */
const readOf = (x: unknown): number => (typeof x === "number" && Number.isInteger(x) && x > 0 ? x : 0);

/**
 * What a view from read number `read` says of the press taken last on
 * ticket `n`. A view from a read numbered at or above the release floor
 * that shows no pending question, or a pending question that is not this
 * press, lets it go; so does one that says this press waited long. A view
 * from a read below the floor never lets it go.
 * @param {Mount} m @param {number} n @param {unknown} v @param {number} read
 */
function settle(m: Mount, n: number, v: unknown, read: number): void {
  const t = m.took.get(n);
  if (!t || read < t.floor || !v || typeof v !== "object") return;
  if ((v as { pending?: unknown }).pending === null) {
    m.took.delete(n);
    return;
  }
  const q = questionOf(v);
  const w = q ? q.waits : null;
  if (w && (w.stale || pressKey(w.kind, w.choice) !== t.key)) m.took.delete(n);
}

/** How long the read after a take waits before it is tried again, by try, in milliseconds; the last is kept. */
const AGAIN_MS = [250, 500, 1000, 2000, 4000, 8000];
/** How long one try of the read after a take waits for its answer before it is given up, as the source waits for its host. */
const READ_MS = ASK_MS;
/** The most tries of the read after a take; past them the press stays held, as sent. */
const READ_TRIES = 40;

/** Whether a refusal lasts, so the same read would be refused again: a 4xx but a timeout, too early, or too many. @param {Answer} a */
const lasting = (a: Answer): boolean => a.status >= 400 && a.status < 500 && a.status !== 408 && a.status !== 425 && a.status !== 429;

/** Whether an answer's body is a ticket's view: an object with no error that carries any part of one. @param {unknown} b */
function isView(b: unknown): boolean {
  if (!b || typeof b !== "object" || Array.isArray(b)) return false;
  const v = b as Record<string, unknown>;
  return typeof v.error !== "string" && ("pending" in v || "question" in v || "actions" in v);
}

/**
 * Starts one read of ticket `n`'s view, numbered from the counter, and
 * draws every drawing of the ticket from it. A read that fails (no answer
 * in time, a refusal that may pass, or no view in it) is tried again, each
 * time later, while the press `t` is still the ticket's held one; each try
 * takes a new number. A refusal that lasts is not tried again, nor is a
 * read past its last try. Its waits run on the page's own timers, and its
 * answer and its waits touch nothing once the part has ended or the page
 * is gone.
 * @param {Mount} m @param {number} n @param {Took} t @param {number} [tries]
 */
function readAfter(m: Mount, n: number, t: Took, tries = 0): void {
  const src = m.ctx.source;
  const W = pageOf(m.ctx.document);
  if (!src || !W || !m.live() || here !== m || m.took.get(n) !== t) return;
  const read = nextRead++;
  // This try's timers: its deadline, then the wait before the next try.
  const timers = new Set<number>();
  let over = false;
  const stop = (): void => {
    over = true;
    for (const id of timers) W.clearTimeout(id);
    timers.clear();
    m.ends.delete(stop);
  };
  m.ends.add(stop);
  const up = (): boolean => !over && m.live() && here === m && pageOf(m.ctx.document) === W;
  const again = (a: Answer | null): void => {
    if (!up() || m.took.get(n) !== t || (a && lasting(a)) || tries + 1 >= READ_TRIES) return stop();
    for (const id of timers) W.clearTimeout(id);
    timers.clear();
    timers.add(
      W.setTimeout(() => {
        stop();
        readAfter(m, n, t, tries + 1);
      }, AGAIN_MS[Math.min(tries, AGAIN_MS.length - 1)]),
    );
  };
  let answered = false;
  const answer = (a: Answer | null): void => {
    if (answered || over) return;
    answered = true;
    if (!up()) return stop();
    if (!a || !a.ok || !isView(a.body)) return again(a);
    stop();
    settle(m, n, a.body, read);
    for (const d of [...m.drawings]) if (d.n === n) d.redraw(a.body, read);
  };
  // A read that never answers is given up once its time is up.
  timers.add(W.setTimeout(() => answer(null), READ_MS));
  void (async (): Promise<void> => {
    let a: Answer | null = null;
    try {
      a = await src.get("/t/" + n + "/view");
    } catch {
      a = null;
    }
    answer(a);
  })();
}

/**
 * A press the annex took: remembered as the ticket's last with its release
 * floor, the number of the next read to start, so no drawing sends it
 * again, and every drawing of the ticket on the page is drawn from the
 * answer (or the press marked sent where the answer has no view or the
 * drawing is not on the page). The answer is no read at or above the
 * floor, so it does not let the press go. When it has no view, or shows
 * no pending question (null or none given), one read starts at once after
 * it, tried again while it fails.
 * @param {Mount} m @param {number} n @param {string} key @param {unknown} v
 */
function tookOn(m: Mount, n: number, key: string, v: unknown): void {
  const t: Took = { key, view: v, floor: nextRead };
  m.took.set(n, t);
  for (const d of [...m.drawings]) {
    if (d.n !== n) continue;
    if (v === undefined || !d.redraw(v, 0)) d.mark(key);
  }
  if (!v || typeof v !== "object" || (v as { pending?: unknown }).pending == null) readAfter(m, n, t);
}

/** The press taken last on ticket `n` with this key, if it still holds. @param {Mount | null} m @param {number} n @param {string} key */
const tookBefore = (m: Mount | null, n: number, key: string): Took | undefined => {
  const t = m ? m.took.get(n) : undefined;
  return t && t.key === key ? t : undefined;
};

/** Whether the part mounted on `ctx` when a press was drawn is still mounted. @param {ViewCtx} ctx */
function liveness(ctx: ViewCtx): () => boolean {
  const mine = here && here.ctx === ctx ? here : null;
  return () => !!mine && mine.live() && here === mine;
}

/** The answer when no annex could be asked: said as the unread sentence. */
const UNSENT: Answer = { ok: false, status: 0, body: null } as Answer;

/**
 * Sends one press on ticket `n`. A press made while another on the ticket
 * is on its way waits for that one's answer first, and is not sent when
 * the part has ended by then. Until its answer comes it is on its way
 * (wayOf), so the same press made again joins it instead of being sent.
 * The press on its way: its p is the annex's answer, or null when it was
 * not sent; whoever reads it asks whether its own part is still mounted.
 * @param {ViewCtx} ctx @param {number} n @param {object} body @param {() => boolean} live
 */
function act(ctx: ViewCtx, n: number, body: { kind: string; choice?: string; text?: string }, live: () => boolean): Way {
  const before = onTheWay.get(n);
  const key = keyOf(n, body);
  const way: Way = { n, kind: body.kind, p: Promise.resolve(null), owner: live, said: false };
  onTheWay.set(n, way);
  sending.set(key, way);
  way.p = (async (): Promise<Answer | null> => {
    try {
      if (before) await before.p;
      if (!live()) return null;
      if (!ctx.source) return UNSENT;
      try {
        return await ctx.source.request("POST", "/t/" + n + "/act", JSON.stringify(body));
      } catch {
        return UNSENT;
      }
    } finally {
      // Off the way before anyone reads the answer, so a row drawn from it is drawn on.
      if (onTheWay.get(n) === way) onTheWay.delete(n);
      if (sending.get(key) === way) sending.delete(key);
    }
  })();
  return way;
}

/**
 * What follows a press the annex took: the chat read again so its notes
 * show, the rows told to read the ticket again, and the ticket view closed
 * when it is open, wherever the press was made, as the prototype closes
 * it. Nothing when the part is no longer mounted.
 * @param {ViewCtx} ctx @param {number} n
 */
async function taken(ctx: ViewCtx, n: number, live: () => boolean): Promise<void> {
  const d = ctx.document;
  const W = d.defaultView as (Window & typeof globalThis) | null;
  if (!W || !live()) return;
  const sheet = d.getElementById("obeya-sheet") as HTMLDialogElement | null;
  if (sheet && sheet.open && typeof sheet.close === "function") sheet.close();
  d.dispatchEvent(new W.CustomEvent(QUESTION_SENT, { detail: { n } }));
  let reload: unknown = null;
  try {
    reload = ((await import("./chat.js")) as Record<string, unknown>).reloadChat;
  } catch {
    reload = null;
  }
  if (!live()) return;
  if (typeof reload === "function") await (reload as () => Promise<void>)();
  else ctx.toast("The chat is not there to show what was sent.");
}

/** Marks a press busy until its answer comes. @param {HTMLButtonElement} b @param {string} label */
function busy(b: HTMLButtonElement, label: string): () => void {
  b.disabled = true;
  b.setAttribute("aria-busy", "true");
  if (label) b.textContent = label;
  return () => b.removeAttribute("aria-busy");
}

/**
 * Reply to the planner asks for the person's words first (D16), in the
 * page's dialog: they go to the ticket as the person's, and the planner
 * reads them on its next turn. Nothing is sent until Send the reply is
 * pressed; a refusal shows in the form and the words stay. When the
 * annex says a reply already waits, its press reads as sent, and the form
 * says the annex's words and that these words were not sent. While the
 * reply is on its way Keep it and Esc do not close the form, a refusal
 * that comes once it was closed all the same is said aloud, and no second
 * reply on the ticket is sent. The form ends with the part: once the part
 * has ended it is closed and sends nothing.
 * @param {ViewCtx} ctx @param {number} n @param {(a: Answer) => void} [done] what a taken reply does to the press that opened the form
 * @returns {HTMLFormElement | null} the form, or null when the page has no dialog or the part is not mounted
 */
export function askReply(ctx: ViewCtx, n: number, done?: (a: Answer) => void): HTMLFormElement | null {
  const d = ctx.document;
  const live = liveness(ctx);
  const dlg = d.getElementById("obeya-confirm") as HTMLDialogElement | null;
  const mount = mountOn(ctx);
  if (!dlg || !mount) return null;
  const f = html`<form class="obeya-hold-form obeya-reply-form"></form>` as HTMLFormElement;
  const h = html`<h2>${"Reply to the planner on #" + n}</h2>` as HTMLElement;
  h.id = "obeya-confirm-title";
  const words = html`<textarea class="obeya-hold-why obeya-reply-text" placeholder="Your answer to its open points" rows="4"></textarea>` as HTMLTextAreaElement;
  words.required = true;
  words.minLength = 1;
  // As the prototype and the scenario have it; replyRefused counts as the annex does.
  words.maxLength = REPLY_MAX;
  words.setAttribute("aria-label", "Your reply to the planner on #" + n);
  const keep = html`<button class="obeya-btn" type="button">Keep it</button>` as HTMLButtonElement;
  keep.addEventListener("click", () => {
    if (!keep.disabled) end();
  });
  const go = html`<button class="obeya-btn obeya-primary" type="submit">Send the reply</button>` as HTMLButtonElement;
  // A refusal shows here, and the words stay, so nothing is typed again.
  const why = html`<p class="obeya-reply-said" role="alert"></p>` as HTMLElement;
  const foot = html`<div class="obeya-confirm-foot"></div>` as HTMLElement;
  foot.append(keep, go);
  f.append(h, html`<p>Your words are posted on the ticket as yours. The planner reads them on its next turn.</p>` as Node, words, why, foot);
  const again = (said: string): void => {
    keep.disabled = false;
    go.disabled = false;
    go.removeAttribute("aria-busy");
    go.textContent = "Send the reply";
    why.textContent = said;
  };
  f.addEventListener("submit", (e) => {
    e.preventDefault();
    const text = words.value.trim();
    if (!text || go.disabled || !live()) return;
    why.textContent = "";
    const said = replyRefused(text) ?? (replyWay(n) ? REPLY_ON_ITS_WAY : tookBefore(mount, n, pressKey("reply", "")) ? REPLY_WAITS : null);
    if (said) return again(said);
    busy(go, "Sending…");
    // Nothing closes the form while the reply is on its way, so its answer is seen.
    keep.disabled = true;
    const way = act(ctx, n, { kind: "reply", text }, live);
    void way.p.then(async (a) => {
      // The part ended: the form and the page are left as they are.
      if (!a || !live()) return;
      const mine = speaks(way, true, live);
      if (!a.ok && sentAlready(a)) {
        // A reply already waits: its press reads as sent, and these words,
        // which the annex did not take, stay in the form, said not sent.
        const said = refusal(a) + " " + REPLY_NOT_SENT;
        again(said);
        if (!mine) return;
        tookOn(mount, n, pressKey("reply", ""), undefined);
        if (done) done(a);
        // Closed all the same: it is said where the person sees it.
        if (f.parentNode !== dlg || !dlg.open) ctx.toast(said);
        return;
      }
      if (!a.ok) {
        again(refusal(a));
        // Closed all the same: the refusal is said where the person sees it.
        if (mine && (f.parentNode !== dlg || !dlg.open)) ctx.toast(refusal(a));
        return;
      }
      end();
      if (!mine) return;
      tookOn(mount, n, pressKey("reply", ""), viewOf(a));
      if (done) done(a);
      await taken(ctx, n, live);
    });
  });
  // Closed with the part, or once taken; a form another part put in the
  // dialog since is left as it is.
  // Esc does not close the form while its reply is on its way.
  const hold = (e: Event): void => {
    if (keep.disabled && f.parentNode === dlg) e.preventDefault();
  };
  const end = (): void => {
    mount.ends.delete(end);
    dlg.removeEventListener("cancel", hold);
    if (f.parentNode !== dlg) return;
    f.remove();
    if (dlg.open) dlg.close();
  };
  mount.ends.add(end);
  dlg.addEventListener("cancel", hold);
  dlg.replaceChildren(f);
  if (!dlg.open) dlg.showModal();
  words.focus();
  return f;
}

/**
 * The presses of ticket `n`'s question, for a row another part draws:
 * the stale line first when there is one, then each answer, then Reply to
 * the planner. A press is busy until the annex answers, and then every
 * drawing of the ticket's question is drawn anew from the view the annex
 * answered with. A press the annex took is not sent again from any
 * drawing, this one or another, old or new: it reads as sent. It is let
 * go only by a view from a read numbered at or above its release floor
 * (the number of the next read to start after the act answer arrived)
 * which shows no pending question, or a pending question that is not this
 * press, or says this press waited long; or by another press taken on the
 * ticket, or the part ending. A view from a read below the floor, or with
 * no number, never lets it go and never draws it on.
 * @param {ViewCtx} ctx @param {number} n @param {unknown} view the ticket's view as the row read it
 * @param {number} [read] the number its read took when it started (ticketRead); none is below every floor
 */
export function questionPresses(ctx: ViewCtx, n: number, view: unknown, read?: number): HTMLElement[] {
  const live = liveness(ctx);
  const mount = mountOn(ctx);
  // What is on the page now: every press drawn from this call, the first
  // or a later drawing, redraws the same place.
  let current: HTMLElement[] = [];
  // Each press drawn, by its key as the question offers it.
  let keyed = new Map<HTMLButtonElement, string>();
  // Drawn anew from a view, in the place of the old; false when none of it
  // is on the page or the view has no question, and the old is left as is.
  const redraw = (v: unknown, r: number): boolean => {
    const first = current.find((e) => e.isConnected);
    if (!first) return false;
    const fresh = draw(v, r);
    if (!fresh.els.length) return false;
    first.before(...fresh.els);
    for (const e of current) e.remove();
    current = fresh.els;
    keyed = fresh.keyed;
    return true;
  };
  const mark = (key: string): void => {
    for (const [b, k] of keyed) {
      if (k !== key) continue;
      b.disabled = true;
      b.removeAttribute("aria-busy");
      b.textContent = SENT;
    }
  };
  const drawing: Drawing = { n, redraw, mark, onPage: () => current.some((e) => e.isConnected) };
  // A press busy until its answer: one drawing says a refusal and what
  // follows a taken press (speaks); the others are drawn from the answer.
  const follow = (b: HTMLButtonElement, way: Way, own: boolean, key: string): void => {
    const free = busy(b, "");
    void way.p.then(async (a) => {
      // The part ended: the press and the page are left as they are.
      if (!live()) return;
      free();
      const mine = speaks(way, own, live);
      if (a && !a.ok && sentAlready(a)) {
        // Sent already: it reads as sent and is off, never a failure, and
        // what follows a taken press follows.
        if (mine && mount) {
          tookOn(mount, n, key, undefined);
          await taken(ctx, n, live);
        } else {
          b.disabled = true;
          b.textContent = SENT;
        }
        return;
      }
      if (!a || !a.ok) {
        b.disabled = false;
        if (a && mine) ctx.toast(refusal(a));
        return;
      }
      if (!mine || !mount) return;
      tookOn(mount, n, key, viewOf(a));
      await taken(ctx, n, live);
    });
  };
  const draw = (v: unknown, r: number): { els: HTMLElement[]; keyed: Map<HTMLButtonElement, string> } => {
    const q = questionOf(v);
    const keys = new Map<HTMLButtonElement, string>();
    if (mount) settle(mount, n, v, r);
    if (!q) return { els: [], keyed: keys };
    const els: HTMLElement[] = [];
    if (q.stale) els.push(html`<p class="obeya-pending">${q.stale}</p>` as HTMLElement);
    for (const p of q.presses) {
      const key = pressKey(p.kind, p.choice);
      const sent = p.enabled && !!tookBefore(mount, n, key);
      const b = html`<button class=${p.kind === "answer" ? "obeya-btn obeya-primary" : "obeya-btn"} type="button">${sent ? SENT : p.label}</button>` as HTMLButtonElement;
      b.disabled = sent || !p.enabled;
      if (p.why) b.title = p.why;
      keys.set(b, key);
      // The same press on its way, from this drawing or another: busy, with its answer.
      const body = { kind: "answer", choice: p.choice };
      const way = !p.enabled || sent ? undefined : p.kind === "reply" ? replyWay(n) : wayOf(n, body);
      if (way) follow(b, way, false, key);
      b.addEventListener("click", () => {
        if (b.disabled || !live()) return;
        // Taken already, from whatever drawing: drawn from its answer, and not sent.
        const before = tookBefore(mount, n, key);
        if (before) {
          if (before.view === undefined || !redraw(before.view, 0)) mark(key);
          return;
        }
        if (p.kind === "reply") {
          // Once taken, the reply's press reads as sent, so it is not made twice.
          askReply(ctx, n, (a) => {
            const v = viewOf(a);
            if (v === undefined || !redraw(v, 0)) mark(key);
          });
          return;
        }
        const joined = wayOf(n, body);
        follow(b, joined ?? act(ctx, n, body, live), !joined, key);
      });
      els.push(b);
    }
    return { els, keyed: keys };
  };
  const first = draw(view, readOf(read));
  current = first.els;
  keyed = first.keyed;
  if (mount) {
    // Drawings no longer on the page are let go, but not one made in this
    // turn: it is put on the page once its caller has them all.
    for (const d of mount.drawings) if (!d.onPage() && !mount.young.has(d)) mount.drawings.delete(d);
    mount.drawings.add(drawing);
    mount.young.add(drawing);
    if (mount.young.size === 1) queueMicrotask(() => mount.young.clear());
  }
  return current;
}

/** The chip of a status line: the stage it left, the one it reached, and the factory's words. @param {StatusChip} s */
export function statusChip(s: StatusChip): HTMLElement {
  const chip = html`<span class=${s.cls}><span class="obeya-dot"></span><s>${s.from}</s>${"\u2192 " + s.to}</span>` as HTMLElement;
  if (s.says) chip.append(html`<small class="obeya-says">${s.says}</small>` as Node);
  return chip;
}

/** The origin an address has, or null when it does not read. @param {string} url */
function originOf(url: string): string | null {
  try {
    return new URL(url).origin;
  } catch {
    return null;
  }
}

/**
 * The text up to and with the annex's own closing "Try it: ", when the host
 * after it is the place the link opens, so the link takes that host's
 * place; null when the text does not end so. The annex writes the host as
 * the factory gave it (a default port, an IPv4 shorthand, capitals), so
 * the two are compared as origins, each read as the address reads it.
 * @param {string} text @param {TryIt} t
 */
export function beforeTry(text: string, t: TryIt): string | null {
  const m = /Try it: (\S+)\s*$/.exec(text);
  const host = m ? m[1] : undefined;
  // Only a host and port: a path, a query or a login is not the place
  // itself, and a port must be written when its colon is.
  if (!m || !host || /[/\\?#@]/.test(host) || host.endsWith(":")) return null;
  const to = originOf(t.url);
  const said = to ? originOf(to.slice(0, to.indexOf("//") + 2) + host) : null;
  return said !== null && said === to ? text.slice(0, m.index + "Try it: ".length) : null;
}

/**
 * The link to try a change. It opens in a tab of its own; the prototype's
 * plain press opens the preview in the page, which waits for the preview
 * part to offer one.
 * @param {TryIt} t
 */
export function tryLink(t: TryIt): HTMLAnchorElement {
  const a = html`<a class="obeya-try" target="_blank" rel="noopener">${t.host}</a>` as HTMLAnchorElement;
  a.href = t.url;
  return a;
}

/** The chat's seams the status line is drawn through, found by name. */
interface ChatSeams {
  lineKind: (who: string, draw: (l: ChatLine) => Node | null) => void;
  botTurn: (d: Document, body: string | Node, seq?: number, copy?: string) => HTMLElement;
}

// ---- The mount ----

/** The mount drawn last, ended before the part is mounted again. */
let unmount: (() => void) | null = null;

/** Ends the part as mounted last: its listener, and any answer still on its way touches nothing. */
export function unmountBlueprint(): void {
  if (unmount) unmount();
  unmount = null;
}

/** The question's presses for the rows that ask, and the status lines in the chat. */
export function mountBlueprint(ctx: ViewCtx): void {
  unmountBlueprint();
  const d = ctx.document;
  let live = true;
  const mine: Mount = { ctx, live: () => live && pageOf(d) !== null, ends: new Set<() => void>(), drawings: new Set<Drawing>(), took: new Map<number, Took>(), young: new Set<Drawing>() };
  here = mine;
  createRoot((dispose) => {
    const answer = (e: Event): void => {
      const detail = (e as CustomEvent<{ n?: unknown; view?: unknown; read?: unknown; presses?: unknown }>).detail;
      if (!live || !detail || typeof detail.n !== "number" || !Number.isInteger(detail.n) || detail.n <= 0) return;
      detail.presses = questionPresses(ctx, detail.n, detail.view, readOf(detail.read));
    };
    // A reader's read of the ticket view takes its number as it starts.
    const number = (e: Event): void => {
      const detail = (e as CustomEvent<{ read?: unknown }>).detail;
      if (live && detail && typeof detail === "object") detail.read = nextRead++;
    };
    d.addEventListener(QUESTION_ASK, answer);
    d.addEventListener(QUESTION_READ, number);
    unmount = () => {
      live = false;
      if (here === mine) here = null;
      for (const end of [...mine.ends]) end();
      mine.drawings.clear();
      mine.young.clear();
      mine.took.clear();
      d.removeEventListener(QUESTION_ASK, answer);
      d.removeEventListener(QUESTION_READ, number);
      dispose();
    };
  });
  void import("./chat.js")
    .then((m) => m as Record<string, unknown>)
    .catch(() => null)
    .then((m) => {
      if (!live) return;
      if (!m || typeof m.lineKind !== "function" || typeof m.botTurn !== "function") {
        ctx.toast("The chat's status lines are not there.");
        console.error("blueprint: the chat offers no lineKind or botTurn");
        return;
      }
      const chat = m as unknown as ChatSeams;
      chat.lineKind("status", (l) => {
        const text = typeof l.text === "string" ? l.text : "";
        const s = live ? statusOf(l.status) : null;
        // A status line that does not read is drawn as its text, as any line.
        if (!s) return chat.botTurn(d, text, l.seq);
        const box = d.createElement("div");
        const said: Element | Text = chat.botTurn(d, text).querySelector(".obeya-md") ?? d.createTextNode(text);
        // Ready to merge, with the preview up: the link to try it (A22).
        box.append(statusChip(s), said);
        const t = tryOf(l.status);
        if (t) {
          const last = said instanceof Element && said.lastElementChild?.tagName === "P" ? said.lastElementChild : null;
          const where = last ?? box;
          // The annex's text already ends with "Try it: host": its host becomes the link.
          const tail = where.lastChild;
          const kept = tail && tail.nodeType === 3 ? beforeTry(tail.textContent ?? "", t) : null;
          if (kept !== null && tail) {
            tail.textContent = kept;
            where.append(tryLink(t));
          } else where.append(" Try it: ", tryLink(t));
        }
        return chat.botTurn(d, box, l.seq, text);
      });
    });
}
