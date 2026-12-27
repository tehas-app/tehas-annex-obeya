// The chat (U6): the hello of a new chat, the lines of a chat, its
// choices and copies, the thinking sign, and the person's message sent.
// The annex answers everything a message asks: a command, a mention, a
// better chat, the helper's reply. The view sends the words, shows them
// at once, and draws the chat's lines as the annex last gave them (hard
// rule 4: nothing guessed). A message is answered later, by work in the
// background; until the live stream comes, the chat is read again on a
// short timer while it is busy (followChat, the one place the stream
// replaces). The chat's own state (the chat on screen with its version,
// its lines, the messages waiting to be sent, whether it works, the
// person's chats, commands and tickets) is in a page store of its own
// beside the room's (store.ts), useChat. The chat alone writes it: it
// changes a plain working copy and publishes the whole of it into the
// store after every change. The drawing follows the store's rev and
// thinking and draws from the working copy, as chatNow and world give it
// to the box and the commands; another part may read the store whole.
// The room's needs are read again once a chat stops working, so the
// side's reminders follow.
//
// Other parts draw inside the chat through the seams exported here: a
// line kind or a line's field drawn by another part (lineKind, linePart),
// the person's message sent (say), a choice or a press (choose, press),
// the chat opened or read again (openChat, reloadChat), and the copy
// (copyText). A line of a kind nobody draws is drawn as its text (D31).
import type { Answer, ChatRef, NeedRow, Route, Source, ViewCtx } from "./types.js";
import { createEffect, createRoot, html, insert } from "./solid.js";
import { pageStore } from "./state.js";
import { hour, minor, DOWN, NOTHING_NEEDS, NOT_HERE } from "./text.js";
import { md } from "./md.js";
import { baseOf, followRoute, hrefRoute, routeFromLocation, settleRoute, writeRoute } from "./route.js";

// ---- The shapes the annex answers (types.ts lists only the first view's) ----

/** One answer a line offers. */
export interface Choice {
  id: string;
  label: string;
  enabled?: boolean;
  why?: string | null;
}

/** A line's answers: an offer can be left, a question waits on the person. */
export interface Choices {
  offer: boolean;
  items: Choice[];
  chosen?: string | null;
}

/** One line of a chat, as GET /chats/<cid> gives it; other fields ride along. */
export interface ChatLine {
  seq: number;
  at?: number;
  who: string;
  text: string;
  choices?: Choices | null;
  press?: { label: string } | null;
  queued?: string | null;
  [field: string]: unknown;
}

/** A chat as /state lists it and GET /chats/<cid> names it. */
export interface ChatSummary {
  cid: string;
  helper: string;
  title: string | null;
  kind: string;
  ticket: number | null;
  unread?: string | null;
  busy?: boolean;
  waiting?: boolean;
  version: number;
}

/** A command, built in or a person's, as /state lists it. */
export interface Command {
  name: string;
  text: string;
  by?: string | null;
  cid?: string | null;
  shared?: boolean;
  builtin?: boolean;
}

/** A ticket as /tickets lists it, the fields the chat reads. */
export interface TicketRow {
  n: number;
  title: string;
  says?: string;
  frozen?: boolean;
}

/** What /state says beyond the first view's fields (StateBody has not these yet). */
interface WorldBody {
  login?: string;
  chats?: ChatSummary[];
  commands?: Command[];
  needs?: NeedRow[];
}

/** A chat read: the chat, its lines, and whether work runs in it. */
interface ChatBody {
  chat?: ChatSummary;
  lines?: ChatLine[];
  busy?: boolean;
}

// ---- Pure parts (no DOM, no clock, no network) ----

/** How a line is drawn: the person's, a note, or a turn of the helper's (any other kind, D31). */
export function kindOf(who: string): "person" | "note" | "helper" {
  return who === "person" ? "person" : who === "note" ? "note" : "helper";
}

/** The day a line was written, as its mark says it. @param {number} at @param {number} now */
export function dayOf(at: number, now: number): string {
  const ms = (x: number): number => (x < 1e11 ? x * 1000 : x);
  const a = new Date(ms(at));
  const b = new Date(ms(now));
  const day = (d: Date): number => Math.floor(Date.UTC(d.getFullYear(), d.getMonth(), d.getDate()) / 864e5);
  const k = day(b) - day(a);
  if (k === 0) return "Today";
  if (k === 1) return "Yesterday";
  return a.toLocaleDateString("en-GB", { day: "numeric", month: "long" });
}

/** A chat id: nine letters and digits with a letter, as the annex makes them. */
const CHAT_ID = "(?=[0-9]*[a-z])[abcdefghjkmnpqrstuvwxyz23456789]{9}";

/** One part of a text a mention splits it into. */
export type RefPart =
  | { kind: "text"; text: string }
  | { kind: "ticket"; n: number; text: string }
  | { kind: "chat"; cid: string; text: string }
  | { kind: "cmd"; text: string };

/**
 * A text split by its mentions: #123 a ticket, Name#k7m2q9x4a or #k7m2q9x4a
 * a chat, and a /command at the very start when `first`. Whether each is
 * known is the caller's to say.
 * @param {string} text @param {boolean} first
 */
export function refParts(text: string, first: boolean): RefPart[] {
  const split = new RegExp("((?:[A-ZÄÖ][a-zäö]+)?#" + CHAT_ID + "\\b|#\\d{2,6}\\b|^\\/[a-z][a-z0-9-]*)");
  const chat = new RegExp("^(?:[A-ZÄÖ][a-zäö]+)?#(" + CHAT_ID + ")$");
  const out: RefPart[] = [];
  for (const part of text.split(split)) {
    if (!part) continue;
    const cm = part.match(chat);
    const tm = part.match(/^#(\d{2,6})$/);
    if (cm) out.push({ kind: "chat", cid: cm[1] as string, text: part });
    else if (tm) out.push({ kind: "ticket", n: Number(tm[1]), text: part });
    else if (first && /^\/[a-z][a-z0-9-]*$/.test(part)) out.push({ kind: "cmd", text: part });
    else out.push({ kind: "text", text: part });
  }
  return out;
}

/** What a message sent came to: the annex's line and version, or why not. */
export interface Sent {
  ok: boolean;
  line: ChatLine | null;
  version: number | null;
  said: string;
}

/** The path of chat `cid` and what follows it, the id one part of it whatever it holds. @param {string} cid @param {string} [tail] */
export const chatPath = (cid: string, tail = ""): string => "/chats/" + encodeURIComponent(cid) + tail;

/** The annex's own words of a refusal, or the unread sentence. @param {Answer} a */
export function refusal(a: Answer): string {
  const b = a.body as { error?: unknown } | null;
  return a.status !== 0 && b && typeof b.error === "string" && b.error ? b.error : DOWN;
}

/**
 * Sends the person's words to chat `cid`: a version the annex calls stale
 * is sent once more with the version it names, as 1.x did; a call never
 * made or never answered is said as unread, never as sent.
 * @param {Source} source @param {string} cid @param {string} text @param {number} version
 */
export async function sendSay(source: Source, cid: string, text: string, version: number): Promise<Sent> {
  let v = version;
  for (let i = 0; i < 2; i++) {
    const a = await source.request("POST", chatPath(cid, "/say"), JSON.stringify({ text, files: [], version: v }));
    const b = (a.body ?? null) as { line?: ChatLine; version?: number; stale?: boolean } | null;
    if (a.ok) return { ok: true, line: b && b.line ? b.line : null, version: b && typeof b.version === "number" ? b.version : null, said: "" };
    if (i === 0 && a.status === 409 && b && b.stale && typeof b.version === "number") {
      v = b.version;
      continue;
    }
    return { ok: false, line: null, version: b && typeof b.version === "number" ? b.version : null, said: refusal(a) };
  }
  return { ok: false, line: null, version: v, said: DOWN };
}

// ---- The chat's state ----

/** A message shown at once, until the annex's line takes its place. */
interface Pending {
  key: string;
  text: string;
  after: number;
}

/** What the chat holds, plain, read by the drawing once `rev` moves. */
interface Model {
  key: string;
  chat: ChatSummary | null;
  lines: ChatLine[];
  pending: Pending[];
  loading: boolean;
  missing: boolean;
  error: string;
  busy: boolean;
  sending: number;
  login: string;
  chats: ChatSummary[];
  commands: Command[];
  tickets: TicketRow[];
  next: string | null;
}

const blankModel = (): Model => ({
  key: "new",
  chat: null,
  lines: [],
  pending: [],
  loading: false,
  missing: false,
  error: "",
  busy: false,
  sending: 0,
  login: "",
  chats: [],
  commands: [],
  tickets: [],
  next: null,
});

let model: Model = blankModel();

/** A message waiting to be sent, as the store shows it. */
export interface PendingLine {
  key: string;
  text: string;
}

/** The chat's state, read reactively: `rev` moves on every change. */
export interface ChatState {
  rev: number;
  cid: string;
  ticket: number | null;
  busy: boolean;
  thinking: boolean;
  busyCids: string[];
  /** The chat on screen as the annex last named it, its version included. */
  chat: ChatSummary | null;
  lines: ChatLine[];
  pending: PendingLine[];
  loading: boolean;
  missing: boolean;
  error: string;
  login: string;
  chats: ChatSummary[];
  commands: Command[];
  tickets: TicketRow[];
  next: string | null;
}

const blankState = (): ChatState => ({
  rev: 0,
  cid: "",
  ticket: null,
  busy: false,
  thinking: false,
  busyCids: [],
  chat: null,
  lines: [],
  pending: [],
  loading: false,
  missing: false,
  error: "",
  login: "",
  chats: [],
  commands: [],
  tickets: [],
  next: null,
});

/** The chat's page store (the kit's): read reactively, written by publish alone. */
export const useChat = pageStore("chat", {
  state: blankState,
  actions: (set) => ({
    /** The state as the chat now holds it. @param {Omit<ChatState, "rev">} s */
    publish(s: Omit<ChatState, "rev">): void {
      set((d) => {
        Object.assign(d, s);
        d.rev++;
      });
    },
  }),
});

const polls = new Map<string, ReturnType<typeof setTimeout>>();

/** Publishes the whole of the chat's state into its store, copied, so the drawing and the other parts read it. */
function publish(): void {
  useChat().actions.publish({
    cid: model.chat ? model.chat.cid : "",
    ticket: model.chat && model.chat.kind !== "wizard" ? model.chat.ticket : null,
    busy: model.busy,
    thinking: model.busy || model.sending > 0,
    busyCids: [...polls.keys()],
    chat: model.chat ? { ...model.chat } : null,
    lines: model.lines.slice(),
    pending: model.pending.map((p) => ({ key: p.key, text: p.text })),
    loading: model.loading,
    missing: model.missing,
    error: model.error,
    login: model.login,
    chats: model.chats.slice(),
    commands: model.commands.slice(),
    tickets: model.tickets.slice(),
    next: model.next,
  });
}

/** The chat on screen, as other parts read it once `useChat().state.rev` moves. */
export function chatNow(): { chat: ChatSummary | null; lines: readonly ChatLine[]; busy: boolean } {
  return { chat: model.chat, lines: model.lines, busy: model.busy };
}

/** The person's world as /state last said it, for the box and the commands. */
export function world(): { login: string; chats: readonly ChatSummary[]; commands: readonly Command[]; tickets: readonly TicketRow[] } {
  return { login: model.login, chats: model.chats, commands: model.commands, tickets: model.tickets };
}

let ctxNow: ViewCtx | null = null;

const sourceOf = (): Source | null => (ctxNow && ctxNow.source ? ctxNow.source : null);
const note = (text: string): void => {
  if (ctxNow && typeof ctxNow.toast === "function") ctxNow.toast(text);
};

/** The key a chat reference is followed by. @param {ChatRef | null} r */
export const refKey = (r: ChatRef | null): string =>
  !r ? "new" : r.n ? "t" + r.n : r.rid != null ? "r" + r.rid : "c" + (r.cid ?? "");

/** Writes the route of the view, the chat on screen changed as `chat` says. */
function go(chat: ChatRef | null, mode: "push" | "replace", view?: Route["view"]): void {
  const d = ctxNow ? ctxNow.document : null;
  const w = d ? d.defaultView : null;
  if (!d || !w) return;
  const now = routeFromLocation(w.location, baseOf(d));
  const r: Route = { ...now, chat, view: view === undefined ? now.view : view, m: null };
  writeRoute(w.history, w.location, r, mode, baseOf(d));
}

/** The highest line number of the chat on screen. */
const lastSeq = (): number => model.lines.reduce((m, l) => Math.max(m, l.seq || 0), 0);

/** Names the chat on screen by its ticket `n` in the address, in place. @param {number} n */
function byTicket(n: number): void {
  const d = ctxNow ? ctxNow.document : null;
  const w = d ? d.defaultView : null;
  if (!d || !w) return;
  model.key = refKey({ n });
  writeRoute(w.history, w.location, { ...routeFromLocation(w.location, baseOf(d)), chat: { n } }, "replace", baseOf(d));
}

/** A chat answer taken: its lines, its version, whether work runs in it. @param {ChatBody} b */
function take(b: ChatBody): void {
  if (b.chat) model.chat = b.chat;
  if (Array.isArray(b.lines)) {
    model.lines = b.lines;
    model.pending = model.pending.filter((p) => !model.lines.some((l) => l.who === "person" && l.seq > p.after && l.text === p.text));
  }
  model.busy = !!b.busy;
  model.loading = false;
  model.missing = false;
  model.error = "";
}

let opening = 0;
/** The read of the chat last opened, so a message sent while it reads waits for it. */
let opened: Promise<void> = Promise.resolve();

/**
 * Opens the chat a route names: none is the new chat and its hello, a
 * ticket's is read by its number, a chat by its id. What does not read is
 * said so, and a chat that is not the person's is not here (the same
 * words whether it is someone else's or none at all).
 * @param {ChatRef | null} ref
 */
export function openChat(ref: ChatRef | null): Promise<void> {
  opened = openNow(ref);
  return opened;
}

/** openChat's work. @param {ChatRef | null} ref */
async function openNow(ref: ChatRef | null): Promise<void> {
  const k = refKey(ref);
  const turn = ++opening;
  model = { ...model, key: k, chat: null, lines: [], pending: [], loading: !!ref, missing: false, error: "", busy: false };
  publish();
  if (!ref) return;
  const source = sourceOf();
  if ((ref.cid !== undefined && !new RegExp("^" + CHAT_ID + "$").test(ref.cid)) || ref.rid !== undefined) {
    model.loading = false;
    model.missing = true;
    publish();
    return;
  }
  if (!source) {
    model.loading = false;
    model.error = DOWN;
    publish();
    return;
  }
  const a = await source.get(ref.n ? "/t/" + ref.n : chatPath(ref.cid ?? ""));
  if (turn !== opening) return;
  if (!a.ok || !a.body || typeof a.body !== "object") {
    model.loading = false;
    if (a.status === 404 && ref.cid !== undefined) model.missing = true;
    else model.error = refusal(a);
    publish();
    return;
  }
  take(a.body as ChatBody);
  const c = model.chat;
  // A ticket's chat is named by its ticket, as the prototype's address
  // has it: a chat opened by its id that is a ticket's takes the ticket's
  // address in place, its view and its line kept. Only a ticket number the
  // address reads back (a whole number from 1 to 999999999) renames it.
  if (ref.cid !== undefined && c && Number.isInteger(c.ticket) && (c.ticket as number) >= 1 && (c.ticket as number) <= 999999999) byTicket(c.ticket as number);
  publish();
  // Said too of a chat with a line kept for later: it is answered once the
  // person is here, if their ticket's work ended while they were signed out,
  // and the chat is read again to follow that answer.
  if (c && (c.unread || lineWaits())) sayRead(source, c.cid);
  if (c && model.busy) followChat(c.cid);
}

/** Whether a line of the chat on screen is kept for later. */
const lineWaits = (): boolean => model.lines.some((l) => l.queued === "waiting");

/** Says that chat `cid` is read. With a line kept for later the chat is read again after it, to follow the answer. */
function sayRead(source: Source, cid: string): void {
  const waits = lineWaits();
  const said = source.request("POST", chatPath(cid, "/read"), "{}");
  if (waits) void said.then(() => (model.chat && model.chat.cid === cid ? reloadChat() : undefined));
}

/** Reads the chat on screen again, as it now stands. */
export async function reloadChat(): Promise<void> {
  const c = model.chat;
  const source = sourceOf();
  if (!c || !source) return;
  const a = await source.get(chatPath(c.cid));
  if (!a.ok || !a.body || !model.chat || model.chat.cid !== c.cid) return;
  take(a.body as ChatBody);
  publish();
  if (model.busy) followChat(c.cid);
}

/** How often a busy chat is read again, and how many unanswered reads end it. */
const EVERY_MS = 400;
const LOST_AFTER = 3;

/**
 * Follows chat `cid` while work runs in it: reads it again on a short
 * timer until the annex says it is done, on screen or not, and then reads
 * the person's world again so the needs follow. This is the one function
 * the live stream replaces (P6). A read never answered a few times over,
 * or any read the annex refuses, ends the following: the chat is no
 * longer shown as working, the refusal or the unread sentence is said,
 * and the needs are read again (hard rule 4: what is not known to run is
 * never shown running).
 * @param {string} cid
 */
export function followChat(cid: string): void {
  if (polls.has(cid)) return;
  let lost = 0;
  const step = async (): Promise<void> => {
    const source = sourceOf();
    if (!source) return stop();
    const a = await source.get(chatPath(cid));
    if (!polls.has(cid)) return;
    if (a.status === 0 && ++lost < LOST_AFTER) {
      polls.set(cid, setTimeout(() => void step(), EVERY_MS));
      return;
    }
    const b = (a.ok && a.body && typeof a.body === "object" ? a.body : null) as ChatBody | null;
    if (!b) {
      stop();
      if (model.chat && model.chat.cid === cid) {
        model.busy = false;
        publish();
      }
      note(refusal(a));
      await readWorld();
      return;
    }
    lost = 0;
    const here = !!model.chat && model.chat.cid === cid;
    if (here) take(b);
    if (b.busy) {
      if (here) publish();
      polls.set(cid, setTimeout(() => void step(), EVERY_MS));
      return;
    }
    stop();
    if (here && b.chat && (b.chat.unread || lineWaits())) sayRead(source, cid);
    await readWorld();
    if (!here) {
      const c = model.chats.find((x) => x.cid === cid);
      const name = c ? c.title || "New chat" : "New chat";
      note(c && c.waiting ? "A decision is waiting in " + name : "Reply in " + name);
    }
  };
  const stop = (): void => {
    const t = polls.get(cid);
    if (t) clearTimeout(t);
    polls.delete(cid);
    publish();
  };
  polls.set(cid, setTimeout(() => void step(), EVERY_MS));
  publish();
}

/**
 * Reads the person's world again (/state): their chats and commands for
 * the chat and the box, and what needs them for the room's store, so the
 * side's reminders follow a chat that stopped working.
 */
export async function readWorld(): Promise<void> {
  const source = sourceOf();
  if (!source) return;
  const a = await source.get("/state");
  if (!a.ok || !a.body || typeof a.body !== "object") return;
  const b = a.body as WorldBody;
  if (typeof b.login === "string") model.login = b.login;
  if (Array.isArray(b.chats)) model.chats = b.chats;
  if (Array.isArray(b.commands)) model.commands = b.commands;
  if (Array.isArray(b.needs) && ctxNow) ctxNow.store.actions.patch({ needs: b.needs });
  publish();
}

let pendingKeys = 0;

/**
 * The last message sent in each chat, so the next in the same chat waits
 * for it and goes with the version it left. Chats keep their own versions,
 * so a message in one chat never waits on a send in another.
 */
const sendTails = new Map<string, Promise<void>>();
/** The version each chat's last message left, for a chat no longer on screen. */
const sentVersions = new Map<string, number>();

/** The new chat being made, shared by every message sent in the same new chat before it is. */
let making: { turn: number; p: Promise<{ chat: ChatSummary | null; said: string }> } | null = null;

/**
 * Makes the new chat on screen once, however many messages ask for it
 * meanwhile, and names it in the address while the new chat is still the
 * one on screen. A new chat opened anew makes a chat of its own, never
 * the one an earlier new chat was making. @param {Source} source
 */
function makeChat(source: Source): Promise<{ chat: ChatSummary | null; said: string }> {
  if (making && making.turn === opening) return making.p;
  const turn = opening;
  const p = (async () => {
    const made = await source.request("POST", "/chats", "{}");
    const c = made.ok && made.body ? (made.body as { chat?: ChatSummary }).chat : undefined;
    if (!c || typeof c.cid !== "string") return { chat: null, said: refusal(made) };
    if (model.key === "new" && turn === opening) {
      model.chat = c;
      model.key = refKey({ cid: c.cid });
      model.chats = [c, ...model.chats.filter((x) => x.cid !== c.cid)];
      go({ cid: c.cid }, "replace");
    }
    return { chat: c, said: "" };
  })();
  const mine = { turn, p };
  making = mine;
  void p.finally(() => {
    if (making === mine) making = null;
  });
  return p;
}

/**
 * The person's message, in the chat on screen: shown at once, then sent.
 * A new chat is made first, once for all the messages sent while it is
 * made, and the address names it. Messages in one chat go one after
 * another, in the order sent; each chat keeps its own order. A chat still
 * being read is waited for; a chat that could not be read takes no
 * message, and a chat that is not here gives way to a new one. A refusal
 * takes the message off and says why, so the box can be given its words
 * back. `said` is empty and nothing is sent when the chat on screen
 * changed while it was read or while the new chat was made. A message
 * already waiting behind earlier ones in a chat that is left still goes to
 * the chat it was written in, with the version that chat's last message
 * left, or the version just read when the person is back in that chat by
 * then; a stale version is tried once more with the one the annex gives.
 * @param {string} text
 */
export async function say(text: string): Promise<{ ok: boolean; said: string }> {
  const source = sourceOf();
  if (!source) return { ok: false, said: DOWN };
  if (model.loading) {
    const k = model.key;
    await opened;
    if (model.key !== k) return { ok: false, said: "" };
  }
  if (!model.chat) {
    if (model.missing) model = { ...model, key: "new", missing: false, error: "", lines: [] };
    else if (model.key !== "new") return { ok: false, said: model.error || DOWN };
  }
  const p: Pending = { key: "p" + ++pendingKeys, text, after: lastSeq() };
  const drop = (): void => {
    model.pending = model.pending.filter((x) => x !== p);
  };
  model.pending.push(p);
  model.sending++;
  publish();
  try {
    let chat = model.chat;
    if (!chat) {
      const made = await makeChat(source);
      if (!made.chat) {
        drop();
        return { ok: false, said: made.said };
      }
      // The new chat was left while it was made: the words are not sent
      // to a chat no longer on screen, and the box gets them back.
      if (!model.chat || model.chat.cid !== made.chat.cid) {
        drop();
        return { ok: false, said: "" };
      }
      chat = made.chat;
    }
    // Messages go one at a time, in the order sent, each with the version
    // the one before it left, so a version checking annex takes them all.
    const before = sendTails.get(chat.cid) ?? Promise.resolve();
    let done = (): void => undefined;
    const mine = new Promise<void>((r) => (done = r));
    sendTails.set(chat.cid, mine);
    let sent: Sent;
    try {
      await before;
      const now = model.chat && model.chat.cid === chat.cid ? model.chat : null;
      sent = await sendSay(source, chat.cid, text, now ? now.version : (sentVersions.get(chat.cid) ?? chat.version));
      if (sent.version !== null) sentVersions.set(chat.cid, sent.version);
    } finally {
      done();
      if (sendTails.get(chat.cid) === mine) sendTails.delete(chat.cid);
    }
    const here = model.chat && model.chat.cid === chat.cid ? model.chat : null;
    if (here && sent.version !== null) here.version = sent.version;
    if (!sent.ok) {
      drop();
      if (here) void reloadChat();
      return { ok: false, said: sent.said };
    }
    if (here && sent.line && !model.lines.some((l) => l.seq === (sent.line as ChatLine).seq)) model.lines = [...model.lines, sent.line];
    drop();
    if (here) model.busy = true;
    followChat(chat.cid);
    return { ok: true, said: "" };
  } finally {
    model.sending--;
    publish();
  }
}

/** Where a choice sends the page next, as the annex names it. */
interface Go {
  cid?: string;
  ticket?: number;
  view?: string;
  plan?: string;
}

/**
 * Sends a choice made in line `seq` of the chat on screen. The chat goes
 * on working where the choice asks for it, and a choice that opens
 * another chat (by a well formed chat id), a ticket (by a whole number)
 * or the Milestones view writes that address; any other place is not
 * followed.
 * @param {number} seq @param {string} choice
 */
export async function choose(seq: number, choice: string): Promise<boolean> {
  const c = model.chat;
  const source = sourceOf();
  if (!c || !source) return false;
  const a = await source.request("POST", chatPath(c.cid, "/choose"), JSON.stringify({ seq, choice, version: c.version }));
  const b = (a.body ?? null) as { version?: number; go?: Go | null } | null;
  if (b && typeof b.version === "number" && model.chat && model.chat.cid === c.cid) {
    model.chat.version = b.version;
    publish();
  }
  if (!a.ok) {
    note(refusal(a));
    await reloadChat();
    return false;
  }
  if (model.chat && model.chat.cid === c.cid) {
    model.busy = true;
    publish();
  }
  followChat(c.cid);
  const g = b && b.go ? b.go : null;
  if (g && typeof g.cid === "string" && new RegExp("^" + CHAT_ID + "$").test(g.cid)) go({ cid: g.cid }, "push", null);
  else if (g && typeof g.ticket === "number" && Number.isInteger(g.ticket) && g.ticket > 0) go({ n: g.ticket }, "push", null);
  else if (g && g.view === "milestones") {
    const d = ctxNow ? ctxNow.document : null;
    const w = d ? d.defaultView : null;
    if (d && w) writeRoute(w.history, w.location, { ...routeFromLocation(w.location, baseOf(d)), view: "milestones", plan: g.plan === "auto", m: null }, "push", baseOf(d));
  }
  return true;
}

/**
 * The presses the annex may have acted on, by chat and line, with the press
 * the line offered. A press is put here before it is sent and taken out
 * only when the annex refuses it, so a press still awaiting its answer, one
 * whose answer was lost or came back as anything but a 4xx (see
 * mayHaveActed) and one the annex took all stay greyed when their chat is drawn anew,
 * kept apart from the drawn nodes. Only the press the
 * line offers is compared, so a line that gains another field on a read
 * keeps its press greyed; a different press on the line, or the page loaded
 * again, offers it anew. A line whose number is missing or shared is told
 * apart by its text as well, so pressing one such line never greys another,
 * and a press is only ever added or taken out here, never dropped because
 * another line under its number offers something else or was refused the
 * same press.
 */
const sentPresses = new Map<string, Set<string>>();

/** The marks a press on line `l` leaves: its press, and its text with its press. @param {ChatLine} l */
const pressMarks = (l: ChatLine): [string, string] => ["p:" + JSON.stringify(l.press ?? null), "l:" + JSON.stringify([l.text, l.press ?? null])];

/** Whether line `l` is the only one of the chat on screen with its number. @param {ChatLine} l */
const numberedAlone = (l: ChatLine): boolean => typeof l.seq === "number" && model.lines.filter((x) => x.seq === l.seq).length === 1;

/** Whether the press of line `l` in chat `cid` was sent, its offer unchanged since. @param {string} cid @param {ChatLine} l */
function pressSent(cid: string, l: ChatLine): boolean {
  const marks = sentPresses.get(cid + ":" + l.seq);
  if (!marks) return false;
  const [own, line] = pressMarks(l);
  return marks.has(numberedAlone(l) ? own : line);
}

/**
 * Whether an answer leaves open that the annex acted: every answer that is
 * not ok and not a 4xx. None came (status 0); a 5xx may come from a gateway
 * after the call went out, and the annex's own 502 also follows a press it
 * already sent, so every 5xx is kept greyed, although the annex's 500
 * before its version moves and its 502 before the press goes out mean it
 * did not act. Only a 4xx is a refusal.
 * @param {Answer} a
 */
export const mayHaveActed = (a: Answer): boolean => !a.ok && (a.status < 400 || a.status >= 500);

/** What a press that may have acted says, where the annex gave no words that it may be sent. */
export const PRESS_KEPT = "It is not known whether the press went through, so it is not offered again here.";

/**
 * The note for a press answered `a`: the annex's words for a refusal or for
 * the 504 that says it may be sent, the unread sentence for no answer, and
 * otherwise why the press is not offered again, never to try again soon.
 * @param {Answer} a
 */
export function pressRefusal(a: Answer): string {
  if (!mayHaveActed(a) || a.status === 0) return refusal(a);
  const b = a.body as { error?: unknown } | null;
  return a.status === 504 && b && typeof b.error === "string" && b.error ? b.error : PRESS_KEPT;
}

/**
 * Makes the press a line offers on its own. True when the annex took it,
 * false when it refused it, and null when its answer never came or may
 * hide an act (see mayHaveActed). The press
 * is not offered again on this page while the line offers the same press,
 * even when its chat is drawn anew, unless the annex refused it.
 * @param {number} seq @param {ChatLine} [pressed] the line pressed, when more than one has its number
 */
export async function press(seq: number, pressed?: ChatLine): Promise<boolean | null> {
  const c = model.chat;
  const source = sourceOf();
  if (!c || !source) return false;
  const line = pressed ?? model.lines.find((l) => l.seq === seq);
  const key = c.cid + ":" + seq;
  const marks = line ? pressMarks(line) : [];
  if (marks.length) {
    const had = sentPresses.get(key) ?? new Set<string>();
    for (const m of marks) had.add(m);
    sentPresses.set(key, had);
  }
  const a = await source.request("POST", chatPath(c.cid, "/press"), JSON.stringify({ seq, version: c.version }));
  const had = sentPresses.get(key);
  if (!a.ok && !mayHaveActed(a) && had && marks.length) {
    // Refused: the annex did not act, so a drawing that greyed it is redrawn,
    // by its number or, for a line keyed by its place, by place. The press
    // mark stays while another line under the number may have acted on it.
    const [own, mine] = marks;
    had.delete(mine);
    if (![...had].some((m) => m.startsWith("l:") && JSON.stringify((JSON.parse(m.slice(2)) as unknown[])[1]) === own.slice(2))) had.delete(own);
    if (!had.size) sentPresses.delete(key);
    for (const k of [...cache.keys()]) if (k === key || k.startsWith(c.cid + ":@")) cache.delete(k);
    publish();
  }
  const b = (a.body ?? null) as { version?: number; said?: string } | null;
  if (b && typeof b.version === "number" && model.chat && model.chat.cid === c.cid) {
    model.chat.version = b.version;
    publish();
  }
  if (!a.ok) note(pressRefusal(a));
  else if (b && b.said) note(b.said);
  await reloadChat();
  return a.ok ? true : mayHaveActed(a) ? null : false;
}

// ---- Copying ----

/**
 * Copies `text`: the clipboard where the page may use it, otherwise a
 * selected read-only field, as the workshop on plain http needs. True only
 * when it copied.
 * @param {Document} d @param {string} text
 */
export async function copyText(d: Document, text: string): Promise<boolean> {
  const w = d.defaultView;
  try {
    const clip = w && w.isSecureContext ? w.navigator.clipboard : undefined;
    if (clip) {
      await clip.writeText(text);
      return true;
    }
  } catch {
    /* the field below */
  }
  const field = d.createElement("textarea");
  field.value = text;
  field.className = "obeya-copy-field";
  field.setAttribute("readonly", "");
  field.style.position = "fixed";
  field.style.opacity = "0";
  field.style.top = "0";
  d.body.append(field);
  field.select();
  let done = false;
  try {
    done = d.execCommand("copy");
  } catch {
    done = false;
  }
  field.remove();
  return done;
}

/** A copy press: says Copied or Copy failed for a moment. */
function copier(d: Document, cls: string, label: string, text: () => string): HTMLButtonElement {
  const b = html`<button class=${cls} type="button" aria-label=${label}>Copy</button>` as HTMLButtonElement;
  b.addEventListener("click", (e) => {
    e.stopPropagation();
    void copyText(d, text()).then((ok) => {
      b.textContent = ok ? "Copied" : "Copy failed";
      setTimeout(() => {
        b.textContent = "Copy";
      }, 1500);
    });
  });
  return b;
}

// ---- Drawing ----

/** What draws a line kind or a line's field another part owns. */
export type LineDraw = (line: ChatLine) => Node | null;

const kinds = new Map<string, LineDraw>();
const parts = new Map<string, LineDraw>();

/** Each line's nodes, kept while the line reads the same, so a press is never redrawn away. */
const cache = new Map<string, { sig: string; nodes: Node[] }>();

/**
 * Lets another part draw the lines of kind `who` whole, in place of the
 * text the chat would draw for it.
 * @param {string} who @param {LineDraw} draw
 */
export function lineKind(who: string, draw: LineDraw): void {
  kinds.set(who, draw);
  cache.clear();
  publish();
}

/**
 * Lets another part draw a field a helper's line carries (a draft, a
 * change), under the line's text inside its message.
 * @param {string} field @param {LineDraw} draw
 */
export function linePart(field: string, draw: LineDraw): void {
  parts.set(field, draw);
  cache.clear();
  publish();
}

/** The link of a view's address: a plain click opens it here. */
function refLink(d: Document, cls: string, text: string, chat: ChatRef): HTMLAnchorElement {
  const base = baseOf(d);
  const r: Route = { chat, view: null, plan: false, list: null, q: "", m: null };
  const a = d.createElement("a");
  a.className = cls;
  a.textContent = text;
  a.href = (base ? base : "#") + hrefRoute(r);
  a.addEventListener("click", (e) => {
    if (e.button || e.ctrlKey || e.metaKey || e.shiftKey || e.altKey) return;
    e.preventDefault();
    go(chat, "push", null);
  });
  return a;
}

/** The text nodes under `root` that a mention may sit in. */
function textNodes(d: Document, root: Element, skip: string): Text[] {
  const walker = d.createTreeWalker(root, 4 /* NodeFilter.SHOW_TEXT */);
  const out: Text[] = [];
  for (let n = walker.nextNode(); n; n = walker.nextNode()) {
    const p = n.parentElement;
    if (p && !p.closest(skip)) out.push(n as Text);
  }
  return out;
}

/**
 * Mentions in what the person wrote: a known ticket and one's own chat are
 * chips that open them, a command at the start is marked. Another
 * person's chat stays plain text.
 */
function chipify(d: Document, root: Element): void {
  const firstBlock = root.querySelector("p, li, h3, h4, blockquote");
  textNodes(d, root, "code, pre, a, button").forEach((n, k) => {
    const first = k === 0 && !!firstBlock && n === firstBlock.firstChild;
    const frag = d.createDocumentFragment();
    for (const part of refParts(n.nodeValue || "", first)) {
      const t = part.kind === "ticket" ? model.tickets.find((x) => x.n === part.n) : undefined;
      const c = part.kind === "chat" ? model.chats.find((x) => x.cid === part.cid) : undefined;
      if (part.kind === "ticket" && t) {
        const a = refLink(d, "obeya-ref-chip obeya-ticket", part.text, { n: part.n });
        a.title = t.title;
        frag.append(a);
      } else if (part.kind === "chat" && c) {
        const a = refLink(d, "obeya-ref-chip obeya-joined", "", { cid: c.cid });
        a.append(html`<span class="obeya-rc-bot">${c.helper}</span>` as Node, html`<span>${"#" + c.cid}</span>` as Node);
        a.title = c.title || "New chat";
        frag.append(a);
      } else if (part.kind === "cmd") frag.append(html`<span class="obeya-cmd-chip">${part.text}</span>` as Node);
      else frag.append(part.text);
    }
    n.replaceWith(frag);
  });
}

/** Mentions in what the helper or a note says: links to a known ticket and one's own chat. */
function linkify(d: Document, root: Element): void {
  for (const n of textNodes(d, root, "button, a")) {
    const ps = refParts(n.nodeValue || "", false);
    if (!ps.some((p) => p.kind !== "text")) continue;
    const frag = d.createDocumentFragment();
    for (const part of ps) {
      const t = part.kind === "ticket" ? model.tickets.find((x) => x.n === part.n) : undefined;
      const c = part.kind === "chat" ? model.chats.find((x) => x.cid === part.cid) : undefined;
      if (part.kind === "ticket" && t) {
        const a = refLink(d, "obeya-t-link", part.text, { n: part.n });
        a.title = t.title + (t.says ? ", " + t.says : "");
        frag.append(a);
      } else if (part.kind === "chat" && c) {
        const a = refLink(d, "obeya-t-link", part.text, { cid: c.cid });
        a.title = c.title || "New chat";
        frag.append(a);
      } else frag.append(part.text);
    }
    n.replaceWith(frag);
  }
}

/** Markdown as the message's body, escaped by md(). */
function mdBody(text: string): HTMLElement {
  const body = html`<div class="obeya-md"></div>` as HTMLElement;
  body.innerHTML = md(text);
  return body;
}

/** The copy presses of a message and of each code block in it. */
function addCopy(d: Document, m: HTMLElement, text: string): void {
  if (text) m.append(copier(d, "obeya-msg-copy", "Copy this message", () => text));
  for (const pre of m.querySelectorAll("pre")) {
    pre.append(copier(d, "obeya-code-copy", "Copy this code", () => pre.querySelector("code")?.textContent ?? ""));
  }
}

/**
 * A message of the person's, its Markdown drawn and its mentions chips.
 * @param {Document} d @param {string} text @param {number} [seq] @param {string | null} [queued]
 */
export function meMsg(d: Document, text: string, seq?: number, queued?: string | null): HTMLElement {
  const m = html`<div class=${"obeya-msg obeya-me" + (queued === "waiting" ? " obeya-queued" : "")}></div>` as HTMLElement;
  if (seq) m.dataset.obeyaSeq = String(seq);
  const body = mdBody(text);
  chipify(d, body);
  m.append(body);
  if (queued) m.append(html`<span class="obeya-q-mark">${queued === "waiting" ? "Answered when the work is done" : "Answered"}</span>` as Node);
  addCopy(d, m, text);
  return m;
}

/**
 * A turn of the helper's: its face, and the message, Markdown from text or
 * a part drawn by another unit.
 * @param {Document} d @param {string | Node} body @param {number} [seq] @param {string} [copy]
 */
export function botTurn(d: Document, body: string | Node, seq?: number, copy?: string): HTMLElement {
  const row = html`<div class="obeya-say obeya-bot"><svg class="obeya-face" viewBox="0 0 40 40" aria-hidden="true"><use href="#obeya-face"></use></svg></div>` as HTMLElement;
  if (seq) row.dataset.obeyaSeq = String(seq);
  const m = html`<div class="obeya-msg"></div>` as HTMLElement;
  if (typeof body === "string") {
    const b = mdBody(body);
    linkify(d, b);
    m.append(b);
  } else m.append(body);
  addCopy(d, m, copy ?? (typeof body === "string" ? body : ""));
  row.append(m);
  return row;
}

/** A note: who did what, said by Obeya, as plain text with its mentions linked. @param {Document} d @param {string} text @param {number} [seq] */
export function noteLine(d: Document, text: string, seq?: number): HTMLElement {
  const n = html`<div class="obeya-note"></div>` as HTMLElement;
  n.textContent = text;
  linkify(d, n);
  if (seq) n.dataset.obeyaSeq = String(seq);
  return n;
}

/** The mark of a new day between lines. @param {string} text */
export const dayLine = (text: string): HTMLElement => html`<div class="obeya-day">${text}</div>` as HTMLElement;

/**
 * A line's answers as buttons. A press greys every button of the row and
 * marks the one pressed until the annex has answered; when `pick` comes
 * back false (the annex refused it) the row is as the line offers it
 * again, so the person can choose once more. Any other answer, a lost one
 * included, leaves the row greyed until the line is drawn anew; a press
 * the annex may have acted on is drawn greyed again (see press).
 * @param {Choices} ch @param {(id: string) => Promise<unknown>} pick
 */
export function choicesRow(ch: Choices, pick: (id: string) => Promise<unknown>): HTMLElement {
  const row = html`<div class=${"obeya-choices" + (ch.offer ? " obeya-offer" : "")}></div>` as HTMLElement;
  const offered: [HTMLButtonElement, boolean][] = [];
  for (const it of ch.items) {
    const b = html`<button class=${"obeya-choice" + (ch.offer ? " obeya-press" : "") + (ch.chosen === it.id ? " obeya-chosen" : "")} type="button">${it.label}</button>` as HTMLButtonElement;
    b.disabled = it.enabled === false || !!ch.chosen;
    offered.push([b, b.disabled]);
    if (it.why) b.title = it.why;
    b.addEventListener("click", () => {
      for (const [x] of offered) x.disabled = true;
      b.setAttribute("aria-busy", "true");
      void pick(it.id)
        .then((done) => {
          if (done === false) for (const [x, off] of offered) x.disabled = off;
        })
        .finally(() => b.removeAttribute("aria-busy"));
    });
    row.append(b);
  }
  return row;
}

/** The nodes of one line: the line, and its answers after it. */
function drawLine(d: Document, l: ChatLine): Node[] {
  const own = kinds.get(l.who);
  if (own) {
    const n = own(l);
    return n ? [n] : [];
  }
  const kind = kindOf(l.who);
  if (kind === "person") return [meMsg(d, l.text, l.seq, typeof l.queued === "string" ? l.queued : null)];
  if (kind === "note") return [noteLine(d, l.text, l.seq)];
  const out: Node[] = [];
  const extra = [...parts].map(([field, draw]) => (l[field] != null ? draw(l) : null)).filter((n): n is Node => !!n);
  if (extra.length) {
    const box = d.createElement("div");
    if (l.text) {
      const b = mdBody(l.text);
      linkify(d, b);
      box.append(b);
    }
    box.append(...extra);
    out.push(botTurn(d, box, l.seq, l.text));
  } else out.push(botTurn(d, l.text, l.seq));
  const ch = l.choices;
  if (ch && Array.isArray(ch.items) && ch.items.length) out.push(choicesRow(ch, (id) => choose(l.seq, id)));
  else if (l.press && l.press.label) {
    const lost = !!model.chat && pressSent(model.chat.cid, l);
    out.push(choicesRow({ offer: true, items: [{ id: "press", label: l.press.label, enabled: !lost }] }, () => press(l.seq, l)));
  }
  return out;
}

/** The lines of the chat on screen, its messages waiting to be sent, and the day marks. */
function drawLines(d: Document, now: number): Node[] {
  const out: Node[] = [];
  const seen = new Set<string>();
  let prev = "";
  const cid = model.chat ? model.chat.cid : "";
  model.lines.forEach((l, i) => {
    const day = typeof l.at === "number" ? dayOf(l.at, now) : "Today";
    if (prev && day !== prev) out.push(dayLine(day));
    prev = day;
    // A line's number keys its nodes; a line with none, or one already
    // seen, is keyed by its place, so no two lines share nodes.
    let key = cid + ":" + l.seq;
    if (typeof l.seq !== "number" || seen.has(key)) key = cid + ":@" + i;
    const sig = JSON.stringify(l);
    let hit = cache.get(key);
    if (!hit || hit.sig !== sig) {
      hit = { sig, nodes: drawLine(d, l) };
      cache.set(key, hit);
    }
    seen.add(key);
    out.push(...hit.nodes);
  });
  for (const p of model.pending) {
    let hit = cache.get(p.key);
    if (!hit) {
      hit = { sig: p.text, nodes: [meMsg(d, p.text)] };
      cache.set(p.key, hit);
    }
    seen.add(p.key);
    out.push(...hit.nodes);
  }
  for (const k of [...cache.keys()]) if (!seen.has(k)) cache.delete(k);
  return out;
}

/** The ways to start, by the hello. The next release's only once the releases are read (OB-123). */
const STARTS: [string, string, string, string][] = [
  ["obeya-s-plan", '<svg viewBox="0 0 20 20" aria-hidden="true"><path d="M10 4v12M4 10h12" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"/></svg>', "Start a new ticket", "Describe an idea or a problem; it is written up with you."],
  ["obeya-s-stop", '<svg viewBox="0 0 20 20" aria-hidden="true"><path d="M5 14V9a5 5 0 0 1 10 0v5l1.5 1.5h-13zM8.5 17.5h3" stroke="currentColor" stroke-width="1.8" fill="none" stroke-linejoin="round" stroke-linecap="round"/></svg>', "What needs me?", "Decisions and approvals waiting for you."],
  ["obeya-s-build", '<svg viewBox="0 0 20 20" aria-hidden="true"><path d="M5 17V3.5M5 4h9l-2 3.5 2 3.5H5" stroke="currentColor" stroke-width="1.8" fill="none" stroke-linejoin="round" stroke-linecap="round"/></svg>', "", "How far the next release has come."],
];

/** The starts the hello offers: the release's ask by its minor, only once read. @param {string | null} next */
export function startsOf(next: string | null): { cls: string; icon: string; title: string; sub: string }[] {
  return STARTS.filter(([, , title]) => title || next).map(([cls, icon, title, sub]) => ({ cls, icon, title: title || "How is " + next + " going?", sub }));
}

/** What the hello says of the needs, in the page's own words. */
function needsSaid(n: number): string {
  if (n === 0) return NOTHING_NEEDS;
  return n + (n === 1 ? " thing needs you." : " things need you.");
}

/** The hello drawn last, kept while it reads the same, so a start is never redrawn under a press. */
let helloWas: { sig: string; node: Node } | null = null;

/** The hello of a new chat: the helper, the hour's greeting, the needs and the starts. */
function hello(ctx: ViewCtx): Node {
  const s = ctx.store.state;
  const sig = JSON.stringify([hour(new Date()), s.login, s.phase, s.needs.length, model.next]);
  if (helloWas && helloWas.sig === sig) return helloWas.node;
  const node = helloOf(ctx);
  helloWas = { sig, node };
  return node;
}

/** The hello's nodes, made anew. */
function helloOf(ctx: ViewCtx): Node {
  const s = ctx.store.state;
  const starts = html`<div class="obeya-starts"></div>` as HTMLElement;
  for (const x of startsOf(model.next)) {
    const b = html`<button class=${"obeya-start " + x.cls} type="button"><span class="obeya-ic"></span><b>${x.title}</b><small>${x.sub}</small></button>` as HTMLButtonElement;
    (b.firstElementChild as HTMLElement).innerHTML = x.icon;
    b.addEventListener("click", () => void say(x.title).then((r) => (r.ok || !r.said ? undefined : note(r.said))));
    starts.append(b);
  }
  return html`<div class="obeya-hello">
    <svg class="obeya-hello-face" viewBox="0 0 40 40" aria-hidden="true"><use href="#obeya-face"></use></svg>
    <h1>${hour(new Date())}, ${s.login ? html`<span class="obeya-mention">@${s.login}</span><span class="obeya-period">.</span>` : null}</h1>
    ${s.phase === "ready" ? html`<p>${needsSaid(s.needs.length)}</p>` : null}
    ${s.phase === "ready" ? starts : null}
  </div>`;
}

/** A chat that is not here: said plainly, with the way to a new one. */
function notHere(d: Document): Node {
  const n = html`<div class="obeya-note">${NOT_HERE + " "}</div>` as HTMLElement;
  const a = d.createElement("a");
  a.textContent = "Start a new chat";
  a.href = baseOf(d) ? baseOf(d) + "/" : "#/";
  a.addEventListener("click", (e) => {
    e.preventDefault();
    go(null, "push", null);
  });
  n.append(a);
  return n;
}

/** The first reads the chat needs beside the room's: the world, the tickets, the next release. */
async function readFirst(ctx: ViewCtx): Promise<void> {
  const source = ctx.source;
  if (!source) return;
  const [, tickets, releases] = await Promise.all([readWorld(), source.get("/tickets"), source.get("/releases")]);
  if (tickets.ok && tickets.body && typeof tickets.body === "object") {
    const rows = (tickets.body as { tickets?: TicketRow[] }).tickets;
    if (Array.isArray(rows)) model.tickets = rows;
  }
  // The next release by its minor, only when the releases read whole.
  const slots = releases.ok && releases.body && typeof releases.body === "object" ? (releases.body as { slots?: { slot?: string; title?: string | null }[] }).slots : undefined;
  const next = Array.isArray(slots) ? slots.find((x) => x.slot === "next") : undefined;
  model.next = next && next.title ? minor(next.title) || null : null;
  cache.clear();
  publish();
}

/** The mount drawn last, ended before the chat is mounted again, so two never share a node. */
let unmount: (() => void) | null = null;

/** The chat: the hello of a new one, or the chat the address names, with its lines. */
export function mountChat(ctx: ViewCtx): void {
  const d = ctx.document;
  const w = d.defaultView;
  const stream = d.getElementById("obeya-stream");
  if (!stream || !w) return;
  if (unmount) unmount();
  unmount = null;
  ctxNow = ctx;
  for (const t of polls.values()) clearTimeout(t);
  polls.clear();
  cache.clear();
  helloWas = null;
  making = null;
  sendTails.clear();
  sentVersions.clear();
  sentPresses.clear();
  model = blankModel();
  const store = useChat();
  // A reload lands on the address it named, in the form the views write:
  // what it named that is not known drops out before the chat reads it.
  settleRoute(w);
  const read = (): Route => routeFromLocation(w.location, baseOf(d));
  let m: number | null = read().m;
  const follow = (r: Route): void => {
    m = r.m;
    if (refKey(r.chat) !== model.key) void openChat(r.chat);
    else publish();
  };
  const unfollow = followRoute(w, follow);
  // New chat starts one: the address is the base again, a step of its own.
  const newChat = d.getElementById("obeya-newchat");
  const fresh = (): void => {
    if (!w.document) return;
    writeRoute(w.history, w.location, { chat: null, view: null, plan: false, list: null, q: "", m: null }, "push", baseOf(d));
  };
  newChat?.addEventListener("click", fresh);
  const inner = html`<div class="obeya-inner"></div>` as HTMLElement;
  stream.replaceChildren(inner);
  const thinking = d.getElementById("obeya-thinking");
  let shown = "";
  let shownLine: number | null = null;
  let own = 0;
  // One rule for whatever changes a height here, a line, the message box or
  // the window: who stood at the end as it was last drawn sees the new end, and
  // who reads back stays. Asked of the place itself, as a browser tells of a
  // scroll only with its next drawing.
  let end = 0;
  const keep = (move = false): void => {
    if (move || stream.scrollTop >= end - 2) stream.scrollTop = stream.scrollHeight;
    end = stream.scrollHeight - stream.clientHeight;
  };
  const sizes = typeof w.ResizeObserver === "function" ? new w.ResizeObserver(() => keep()) : null;
  sizes?.observe(stream);
  sizes?.observe(inner);
  createRoot((dispose) => {
    unmount = () => {
      unfollow();
      sizes?.disconnect();
      newChat?.removeEventListener("click", fresh);
      dispose();
    };
    insert(inner, () => {
      void store.state.rev;
      if (model.loading) return html`<div class="obeya-skel-wrap obeya-tall">${Array.from({ length: 4 }, () => html`<div class="obeya-skel"></div>`)}</div>`;
      if (model.missing) return notHere(d);
      if (model.error && !model.chat) return html`<div class="obeya-note">${model.error}</div>`;
      if (!model.chat && !model.pending.length) return hello(ctx);
      return drawLines(d, Date.now());
    });
    createEffect(
      () => [store.state.rev, store.state.thinking] as const,
      ([, on]) => {
        if (thinking) thinking.hidden = !on;
        // The line an address names (#m-3) is shown and marked; else the newest.
        for (const f of inner.querySelectorAll(".obeya-found")) f.classList.remove("obeya-found");
        const line = m !== null ? inner.querySelector('[data-obeya-seq="' + m + '"]') : null;
        const now = model.key + (model.loading ? " loading" : "");
        const mine = model.pending.length + model.lines.filter((l) => l.who === "person").length;
        const move = now !== shown || mine > own || (m !== null && m !== shownLine);
        [shown, shownLine, own] = [now, m, mine];
        if (line) {
          const target = line.matches(".obeya-msg, .obeya-note") ? line : (line.querySelector(".obeya-msg") ?? line);
          target.classList.add("obeya-found");
          if (move && typeof (target as HTMLElement).scrollIntoView === "function") {
            (target as HTMLElement).scrollIntoView({ block: "center" });
            end = stream.scrollHeight - stream.clientHeight;
            return;
          }
        }
        keep(move);
      },
    );
  });
  void openChat(read().chat);
  void readFirst(ctx);
}
