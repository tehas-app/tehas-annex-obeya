// The chat's head (U4): its title on top, the press that opens the ticket,
// and the chat's own presses in the corner (the prototype's drawTopic and
// liftTitle, 1953 to 2046). Beside it, the one reading of the ticket on
// screen that the head, the logbook, the progress and the ticket view
// share (the world below): the chat the address names, the annex's view
// of its ticket and the ticket's row, each read once per chat and drawn by
// each part from the same answer. What cannot be read is shown as
// unreadable, never guessed (hard rule 4).
import type { Answer, ConfirmAsk, Route, ViewCtx } from "./types.js";
import { createRoot, createSignal, html, insert } from "./solid.js";
import { baseOf, followRoute, routeFromLocation, writeRoute } from "./route.js";
import { DOWN, NOT_HERE, doneOf, staysOf } from "./text.js";

// ---- The answers' shapes, read at the seam (std4 R4) ----

/** A chat, as GET /chats/<cid> and GET /t/<n> name it. */
export interface ChatHead {
  cid: string;
  helper: string;
  title: string;
  kind: string;
  ticket: number | null;
  filed: number | null;
  joined: boolean;
  pinned: boolean;
  at: number;
}

/** One stage of a ticket's progress, as industry's view gives it. */
export interface StageRead {
  key: string;
  name: string;
  mark: string;
  fact: string;
}

/** One part of a line under the stages. */
export interface DetailPart {
  kind: string;
  pre: string;
  post: string;
  text: string;
  href: string;
  at: number;
  value: string;
}

/** The box under the stages: what is happening now. */
export interface DetailRead {
  at: number | null;
  tone: string;
  ticks: { at: number; total: number } | null;
  rows: DetailPart[][];
}

/** One entry of the issue's logbook. */
export interface LogEntry {
  at: number;
  who: string;
  kind: string;
  text: string;
  /** How many characters of the text the annex left out, "…" in their place; 0 when it is whole. */
  more: number;
  reason: string;
  of: number | null;
}

/** The millwright's open question on a ticket, and whether this person's comment is its answer. */
export interface TicketAsk {
  question: string;
  options: string[];
  answers: boolean;
}

/** The annex's view of a ticket (GET /t/<n>/view), the fields the room reads. */
export interface TicketView {
  issue: number;
  title: string;
  url: string;
  says: string;
  stateKind: string;
  log: LogEntry[];
  stages: StageRead[] | null;
  detail: DetailRead | null;
  text: string;
  changesUnread: boolean;
  tryIt: unknown;
  stage: string;
  frozen: boolean;
  /** The person's login, as the tracker names them. */
  you: string;
  /** Why no comment is taken now, or "". */
  lock: string;
  ask: TicketAsk | null;
  /** Whether the factory's question waits; `replyWhy` says why this person's words are no answer to it, or "". */
  question: boolean;
  replyWhy: string;
  /** The words on the press that starts stopped work again, "" when it is not offered. */
  retry: string;
}

/** A ticket's row, as GET /tickets last said it. */
export interface TicketRow {
  n: number;
  title: string;
  url: string;
  author: string;
  stage: string;
  says: string;
  isEpic: boolean;
  epic: number | null;
  parts: number[];
  release: string;
  labels: string[];
  tryIt: unknown;
  frozen: boolean;
}

const obj = (v: unknown): Record<string, unknown> | null => (v !== null && typeof v === "object" && !Array.isArray(v) ? (v as Record<string, unknown>) : null);
const str = (v: unknown): string => (typeof v === "string" ? v : "");
const num = (v: unknown): number | null => (typeof v === "number" && Number.isFinite(v) ? v : null);
const whole = (v: unknown): number | null => (typeof v === "number" && Number.isInteger(v) && v > 0 ? v : null);

/** A chat from an answer's body, or null when it does not read. Pure. @param {unknown} body */
export function readChat(body: unknown): ChatHead | null {
  const c = obj(obj(body)?.chat);
  if (!c || typeof c.cid !== "string" || !c.cid) return null;
  return {
    cid: c.cid,
    helper: str(c.helper),
    title: str(c.title),
    kind: str(c.kind) || "wizard",
    ticket: whole(c.ticket),
    filed: whole(c.filed),
    joined: c.joined === true,
    pinned: c.pinned === true,
    at: num(c.at) ?? 0,
  };
}

/** The ticket a chat is about: its own, or the draft's once filed. Pure. @param {ChatHead} c */
export const ticketOfChat = (c: ChatHead): number | null => (c.kind === "wizard" ? c.filed : c.ticket);

function readPart(v: unknown): DetailPart | null {
  const p = obj(v);
  if (!p || typeof p.kind !== "string") return null;
  const value = p.value;
  return {
    kind: p.kind,
    pre: str(p.pre),
    post: str(p.post),
    text: str(p.text),
    href: str(p.href),
    at: num(p.at) ?? 0,
    value: typeof value === "number" || typeof value === "string" ? String(value) : "",
  };
}

/** The most steps a line under the stages draws. */
export const MAX_TICKS = 200;

/** A ticket's view from an answer's body, or null when it does not read. Pure. @param {unknown} body */
export function readView(body: unknown): TicketView | null {
  const v = obj(body);
  if (!v || whole(v.issue) === null) return null;
  const pr = obj(v.progress);
  const stages = pr && Array.isArray(pr.stages)
    ? pr.stages.map((x) => obj(x)).filter((x): x is Record<string, unknown> => !!x && typeof x.key === "string" && typeof x.name === "string")
        .map((x) => ({ key: str(x.key), name: str(x.name), mark: str(x.mark) || "todo", fact: str(obj(x.fact)?.text) }))
    : null;
  const d = pr ? obj(pr.detail) : null;
  const ticks = d ? obj(d.ticks) : null;
  const detail: DetailRead | null = d
    ? {
        at: num(d.at),
        tone: str(d.tone),
        // A count past any line of steps is a bad answer, not a line to draw one mark at a time.
        ticks: ticks && whole(ticks.total) !== null && (whole(ticks.total) as number) <= MAX_TICKS && num(ticks.at) !== null ? { at: num(ticks.at) as number, total: whole(ticks.total) as number } : null,
        rows: (Array.isArray(d.rows) ? d.rows : []).map((row) => (Array.isArray(row) ? row.map(readPart).filter((x): x is DetailPart => !!x) : [])).filter((row) => row.length > 0),
      }
    : null;
  const st = obj(v.state);
  const ask = obj(obj(v.millwright)?.ask);
  const press = (kind: string): Record<string, unknown> | null => (Array.isArray(v.actions) ? v.actions : []).map(obj).find((a) => a?.kind === kind) ?? null;
  const reply = press("reply");
  const retry = press("retry");
  return {
    issue: whole(v.issue) as number,
    title: str(v.title),
    url: str(v.url),
    says: str(st?.says),
    stateKind: str(st?.kind),
    log: (Array.isArray(v.logbook) ? v.logbook : []).map((x) => obj(x)).filter((x): x is Record<string, unknown> => !!x)
      .map((x) => ({ at: num(x.at) ?? 0, who: str(x.who), kind: str(x.kind), text: str(x.text), more: whole(x.more) ?? 0, reason: str(x.reason), of: whole(x.of) })),
    stages: stages && stages.length ? stages : null,
    detail,
    text: str(v.text),
    changesUnread: v.changes_unread === true,
    tryIt: v.tryIt ?? null,
    stage: str(v.stage),
    frozen: v.frozen === true,
    you: str(v.you),
    lock: str(v.lock),
    ask: ask && str(ask.question) ? { question: str(ask.question), options: (Array.isArray(ask.options) ? ask.options : []).filter((o): o is string => typeof o === "string" && !!o), answers: ask.answers !== false } : null,
    question: obj(v.question) !== null,
    replyWhy: reply && reply.enabled === false ? str(reply.why) : "",
    retry: retry && retry.enabled !== false ? str(retry.text) : "",
  };
}

/** The rows of /tickets by number, or null when the answer does not read. Pure. @param {unknown} body */
export function readRows(body: unknown): Map<number, TicketRow> | null {
  const b = obj(body);
  if (!b || !Array.isArray(b.tickets)) return null;
  const rows = new Map<number, TicketRow>();
  for (const x of b.tickets) {
    const t = obj(x);
    const n = t ? whole(t.n) : null;
    if (!t || n === null) continue;
    rows.set(n, {
      n,
      title: str(t.title),
      url: str(t.url),
      author: str(t.author),
      stage: str(t.stage),
      says: str(t.says),
      isEpic: t.isEpic === true,
      epic: whole(t.epic),
      parts: Array.isArray(t.parts) ? t.parts.map(whole).filter((k): k is number => k !== null) : [],
      release: str(t.release),
      labels: Array.isArray(t.labels) ? t.labels.filter((l): l is string => typeof l === "string" && !!l) : [],
      tryIt: t.tryIt ?? null,
      frozen: t.frozen === true,
    });
  }
  return rows;
}

/** What an answer that was refused says, else the page's own word for unreadable. Pure. @param {Answer} a */
export function refusal(a: Answer): string {
  const e = obj(a.body)?.error;
  return a.status >= 400 && a.status < 500 && typeof e === "string" && e ? e : DOWN;
}

/**
 * Why a chat could not be read: the annex's own word when it refused, the
 * page's word for a chat that is not here when it said so without one,
 * else unreadable. Pure. @param {Answer} a
 */
export function chatRefusal(a: Answer): string {
  const e = obj(a.body)?.error;
  return a.status === 404 && !(typeof e === "string" && e) ? NOT_HERE : refusal(a);
}

// ---- The world: the ticket on screen, read once and shared ----

/** What the parts read of the chat and ticket on screen. */
export interface Shown {
  route: Route;
  /** The chat the address names, once read; null for a new chat or one not read. */
  chat: ChatHead | null;
  /** Whether the chat could not be read now. */
  chatDown: boolean;
  /** What to say in its place when it could not be. */
  chatWhy: string;
  /** The filed ticket on screen, or null. */
  n: number | null;
  /** The annex's view of ticket n, once read. */
  view: TicketView | null;
  viewDown: boolean;
  /** What to say in place of the view when it could not be read. */
  viewWhy: string;
  /** The rows of /tickets, or null while unread or when they cannot be read. */
  rows: Map<number, TicketRow> | null;
  /** Whether the person put the logbook away, kept in this browser. */
  logHidden: boolean;
}

export interface World {
  ctx: ViewCtx;
  readonly now: Shown;
  /** Read reactively: changes whenever what is shown does. */
  seen: () => number;
  /** Writes a route as a step in history, under the page's base. */
  go(r: Route, mode: "push" | "replace"): void;
  /**
   * Reads the chat on screen and its ticket again, after a press that
   * changed either. Only the latest reading is drawn, whichever answer
   * comes last.
   */
  again(): void;
  hideLog(hide: boolean): void;
  /** The ticket's row, when the rows were read. */
  row(n: number | null): TicketRow | null;
}

/** Where this browser keeps the logbook put away. */
export const LOG_HIDDEN = "obeya-log-hidden";

/** A value this browser keeps, or null where it keeps none. @param {Window | null} w @param {string} key */
export function kept(w: Window | null, key: string): string | null {
  try {
    return w ? w.localStorage.getItem(key) : null;
  } catch {
    return null;
  }
}

/** Keeps a choice in this browser, or forgets it. @param {Window | null} w @param {string} key @param {boolean} on */
export function keep(w: Window | null, key: string, on: boolean): void {
  try {
    if (!w) return;
    if (on) w.localStorage.setItem(key, "1");
    else w.localStorage.removeItem(key);
  } catch {
    /* kept for this page only */
  }
}

/** The key of the chat a route names: a change of it reads the world again. Pure. @param {Route} r */
export function chatKey(r: Route): string {
  const c = r.chat;
  return !c ? "" : c.n ? "n:" + c.n : c.rid != null ? "r:" + c.rid : "c:" + (c.cid ?? "");
}

const worlds = new WeakMap<Document, World>();

/**
 * The world of a document: made by the first part that asks, and the same
 * object for every later one. It follows the address, and reads the chat,
 * its ticket's view and the rows whenever the chat on screen changes.
 * @param {ViewCtx} ctx
 */
export function useWorld(ctx: ViewCtx): World {
  const d = ctx.document;
  const had = worlds.get(d);
  if (had) return had;
  const w = d.defaultView;
  const read = (): Route => (w ? routeFromLocation(w.location, baseOf(d)) : { chat: null, view: null, plan: false, list: null, q: "", m: null });
  const now: Shown = { route: read(), chat: null, chatDown: false, chatWhy: DOWN, n: null, view: null, viewDown: false, viewWhy: DOWN, rows: null, logHidden: kept(w, LOG_HIDDEN) === "1" };
  const [seen, setSeen] = createSignal(0);
  const bump = (): void => {
    setSeen((x) => x + 1);
  };
  // Every reading takes the next number; an answer to any but the latest
  // is dropped, so an older answer that comes last never draws over a
  // newer one, whether the chat changed or the same ticket was read again.
  let reading = 0;
  const loadView = async (n: number, k: number): Promise<void> => {
    const [v, rows] = await Promise.all([ctx.source.get("/t/" + n + "/view"), ctx.source.get("/tickets")]);
    if (k !== reading) return;
    const body = v.ok ? readView(v.body) : null;
    now.view = body && body.issue === n ? body : null;
    now.viewDown = !now.view;
    now.viewWhy = v.ok ? DOWN : refusal(v);
    // Rows that cannot be read now are not shown as they were before.
    now.rows = rows.ok ? readRows(rows.body) : null;
    bump();
  };
  const readChatOf = async (c: NonNullable<Route["chat"]>, k: number): Promise<boolean> => {
    const a = c.n ? await ctx.source.get("/t/" + c.n) : await ctx.source.get("/chats/" + encodeURIComponent(c.cid ?? ""));
    if (k !== reading) return false;
    now.chat = a.ok ? readChat(a.body) : null;
    now.chatDown = !now.chat;
    now.chatWhy = a.ok ? DOWN : chatRefusal(a);
    if (!c.n && now.chat) now.n = ticketOfChat(now.chat);
    bump();
    return true;
  };
  const load = async (): Promise<void> => {
    const k = ++reading;
    const c = now.route.chat;
    now.chat = null;
    now.chatDown = false;
    now.view = null;
    now.viewDown = false;
    now.n = c && c.n ? c.n : null;
    bump();
    if (!c || c.rid != null) return;
    if (!(await readChatOf(c, k))) return;
    if (now.n !== null) await loadView(now.n, k);
  };
  const reread = async (): Promise<void> => {
    const k = ++reading;
    const c = now.route.chat;
    if (!c || c.rid != null) return;
    if (!(await readChatOf(c, k))) return;
    if (now.n !== null) await loadView(now.n, k);
  };
  const world: World = {
    ctx,
    now,
    seen,
    go(r, mode) {
      if (w) writeRoute(w.history, w.location, r, mode, baseOf(d));
    },
    again() {
      void reread();
    },
    hideLog(hide) {
      now.logHidden = hide;
      keep(w, LOG_HIDDEN, hide);
      bump();
    },
    row(n) {
      return n !== null && now.rows ? (now.rows.get(n) ?? null) : null;
    },
  };
  worlds.set(d, world);
  if (w) {
    followRoute(w, (r) => {
      const moved = chatKey(r) !== chatKey(now.route);
      now.route = r;
      if (moved) void load();
      else bump();
    });
  }
  void load();
  return world;
}


/**
 * Reads the ticket on screen again: the seam a press that changes a
 * ticket (U5) calls, so its head, logbook, progress and view say what it
 * is now. A document whose world was never made has nothing to read.
 * @param {Document} d
 */
export function ticketChanged(d: Document): void {
  worlds.get(d)?.again();
}

// ---- The head ----

const PIN = '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M6 2h4l-.6 4.2L12 8.5v1H8.6V14L8 14.6 7.4 14V9.5H4v-1l2.6-2.3z" fill="currentColor"/></svg>';
const BIN = '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3 4.5h10M6.5 4.5V3h3v1.5M4.5 4.5l.6 8.5h5.8l.6-8.5M7 7v4M9 7v4" stroke="currentColor" stroke-width="1.4" fill="none" stroke-linecap="round" stroke-linejoin="round"/></svg>';
const PRIO = '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M5 13V3M5 3 2.5 5.5M5 3l2.5 2.5M11 3v10M11 13l-2.5-2.5M11 13l2.5-2.5" stroke="currentColor" stroke-width="1.5" fill="none" stroke-linecap="round" stroke-linejoin="round"/></svg>';
const STACK = '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M8 2 14 5 8 8 2 5z" fill="currentColor"/><path d="M2.5 8 8 11l5.5-3M2.5 11 8 14l5.5-3" stroke="currentColor" stroke-width="1.4" fill="none" stroke-linecap="round" stroke-linejoin="round"/></svg>';
/** The tracker's mark, beside "Logbook" and on the press that brings it back. */
export const TRACKER_MARK = '<svg class="obeya-log-mark" viewBox="0 0 16 16" aria-hidden="true"><path fill="currentColor" d="M8 0C3.58 0 0 3.58 0 8c0 3.54 2.29 6.53 5.47 7.59.4.07.55-.17.55-.38 0-.19-.01-.82-.01-1.49-2.01.37-2.53-.49-2.69-.94-.09-.23-.48-.94-.82-1.13-.28-.15-.68-.52-.01-.53.63-.01 1.08.58 1.23.82.72 1.21 1.87.87 2.33.66.07-.52.28-.87.51-1.07-1.78-.2-3.64-.89-3.64-3.95 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82.64-.18 1.32-.27 2-.27.68 0 1.36.09 2 .27 1.53-1.04 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48 0 1.07-.01 1.93-.01 2.2 0 .21.15.46.55.38A8.013 8.013 0 0 0 16 8c0-4.42-3.58-8-8-8z"/></svg>';

/** A drawing from the page's own constant markup, never from an answer. @param {Document} d @param {string} svg */
export function icon(d: Document, svg: string): Node {
  const t = d.createElement("template");
  t.innerHTML = svg;
  return t.content.firstChild as Node;
}

/** A ticket's number, or an epic's with its stack. @param {Document} d @param {number} n @param {boolean} epic @param {string} cls */
export function numOf(d: Document, n: number, epic: boolean, cls: string): HTMLElement {
  if (!epic) return html`<span class=${cls}>${"#" + n}</span>` as HTMLElement;
  const s = html`<span class=${cls + " obeya-epic-id"} title=${"Epic #" + n + ", a group of tickets"}></span>` as HTMLElement;
  s.append(icon(d, STACK), "#" + n);
  return s;
}

/** The first letter of a name, whole even when it is outside the basic plane. Pure. @param {string} who */
export const initial = (who: string): string => (Array.from(who)[0] ?? "").toUpperCase();

/** A press: the browser's own listener, as the side's rows have theirs. */
export function onPress<T extends HTMLElement>(el: T, fn: (e: MouseEvent) => void): T {
  el.addEventListener("click", fn);
  return el;
}

/** What the head shows of a chat. Pure. */
export interface Head {
  n: number | null;
  epic: boolean;
  title: string;
  opens: string;
  wizard: boolean;
  own: boolean;
  prio: number | null;
  logShow: boolean;
}

/**
 * The head's model, from the chat and its ticket's row. Pure.
 * @param {ChatHead} c @param {TicketRow | null} row @param {boolean} logHidden
 */
export function headOf(c: ChatHead, row: TicketRow | null, logHidden: boolean): Head {
  const n = ticketOfChat(c);
  const wizard = c.kind === "wizard";
  const epic = c.kind === "epic" || !!(row && row.isEpic);
  return {
    n,
    epic,
    title: c.title || (row ? row.title : ""),
    opens: epic || c.joined ? "Open the epic" : "Open the ticket",
    wizard,
    own: !wizard || !!c.title,
    // A ticket in a release can be prioritized on Milestones; an epic is moved whole there.
    prio: n !== null && row && !row.isEpic && !epic && !c.joined && row.release ? n : null,
    logShow: n !== null && logHidden,
  };
}

// ---- The other parts' seams, found by name ----

/** The seams of other parts the head calls, each found by its name in its part's file (no import of the part). */
export type HeadSeam = "reloadChats";
/** Finds a seam by name: the function, or null when it is not there. */
export type FindHeadSeam = (name: HeadSeam) => Promise<((...args: never[]) => unknown) | null>;

/** What the page says, once for each, of a seam that is not there. */
export const headSeamAbsent = (name: HeadSeam): string => "the chat's head's seam " + name + " is not there";

/**
 * A finder over the parts' files: each seam looked up once, by name, in
 * what its loader gives. One that is not there, or whose part would not
 * load, is said once by name, never silently left out.
 * @param {Record<HeadSeam, () => Promise<unknown>>} loads
 */
export function headSeams(loads: Record<HeadSeam, () => Promise<unknown>>): FindHeadSeam {
  const found = new Map<HeadSeam, Promise<((...args: never[]) => unknown) | null>>();
  return (name) => {
    let f = found.get(name);
    if (!f) {
      f = (async () => {
        try {
          const fn = ((await loads[name]()) as Record<string, unknown> | null)?.[name];
          if (typeof fn === "function") return fn as (...args: never[]) => unknown;
        } catch (e) {
          console.error(headSeamAbsent(name), e);
          return null;
        }
        console.error(headSeamAbsent(name));
        return null;
      })();
      found.set(name, f);
    }
    return f;
  };
}

/** The page's own: the side's chats read again (U3). */
const pageSeams = headSeams({ reloadChats: () => import("./side.js") });
/** How each document's head finds its seams. */
const seamsOf = new WeakMap<Document, FindHeadSeam>();
const findOf = (d: Document): FindHeadSeam => seamsOf.get(d) ?? pageSeams;

/**
 * The head's own question, drawn in the page's dialog with presses that
 * are elements with their own listeners, the way the page's confirm in
 * app.ts draws them too. A page with no dialog asks through ctx.confirm.
 */
export function askFirst(ctx: ViewCtx, ask: ConfirmAsk): Promise<boolean> {
  const d = ctx.document;
  const dlg = d.getElementById("obeya-confirm") as HTMLDialogElement | null;
  if (!dlg || typeof dlg.showModal !== "function") return ctx.confirm(ask);
  return new Promise<boolean>((done) => {
    let settled = false;
    const settle = (yes: boolean): void => {
      if (settled) return;
      settled = true;
      dlg.removeEventListener("close", shut);
      if (dlg.open) dlg.close();
      done(yes);
    };
    const shut = (): void => settle(false);
    const p = (cls: string | null, text: string): HTMLElement => {
      const e = d.createElement("p");
      if (cls) e.className = cls;
      e.textContent = text;
      return e;
    };
    const title = d.createElement("h2");
    title.id = "obeya-confirm-title";
    title.textContent = ask.title;
    const parts: HTMLElement[] = [title];
    if (ask.what !== undefined) parts.push(p("obeya-confirm-what", ask.what));
    if (ask.why !== undefined) parts.push(p(null, ask.why));
    if (ask.note !== undefined) parts.push(p("obeya-confirm-note", ask.note));
    const foot = d.createElement("div");
    foot.className = "obeya-confirm-foot";
    const no = d.createElement("button");
    no.type = "button";
    no.className = "obeya-btn";
    no.textContent = ask.no ?? "Cancel";
    no.addEventListener("click", () => settle(false));
    const yes = d.createElement("button");
    yes.type = "button";
    yes.className = "obeya-btn" + (ask.danger ? " obeya-danger" : " obeya-primary");
    yes.textContent = ask.yes ?? "Yes";
    yes.addEventListener("click", () => settle(true));
    foot.append(no, yes);
    parts.push(foot);
    dlg.replaceChildren(...parts);
    dlg.addEventListener("close", shut);
    if (!dlg.open) dlg.showModal();
  });
}

/** Removes a chat, once the person says so. */
async function askRemove(world: World, c: ChatHead, n: number | null): Promise<void> {
  const ctx = world.ctx;
  const yes = await askFirst(ctx, {
    title: "Remove this chat?",
    what: c.title,
    why: "This conversation is kept only here. It is not part of " + (n ? "#" + n + " or its logbook" : "any ticket or logbook") + ", so once it is removed it cannot be brought back.",
    note: n ? "#" + n + " and its comments stay just as they are." : "No ticket changes.",
    yes: "Remove chat",
    no: "Keep it",
    danger: true,
  });
  if (!yes) return;
  const a = await ctx.source.request("DELETE", "/chats/" + encodeURIComponent(c.cid), JSON.stringify({ log: false, answers_ask: false }));
  if (!a.ok) {
    ctx.toast(doneOf(a, refusal(a)), staysOf(a));
    return;
  }
  ctx.toast(doneOf(a, "The chat is removed."), staysOf(a));
  // The side and the search read the chats again, so the chat is gone from both.
  const again = (await findOf(ctx.document)("reloadChats")) as (() => void) | null;
  try {
    again?.();
  } catch (e) {
    console.error(e);
  }
  world.go({ chat: null, view: null, plan: false, list: null, q: "", m: null }, "replace");
}

/** Pins the chat to the top, or unpins it. */
async function togglePin(world: World, c: ChatHead, b: HTMLButtonElement): Promise<void> {
  b.disabled = true;
  b.setAttribute("aria-busy", "true");
  // The chat on screen is named by the address, not by one reading of it:
  // another reading may land while the pin is on its way.
  const on = chatKey(world.now.route);
  const a = await world.ctx.source.request("POST", "/chats/" + encodeURIComponent(c.cid) + "/pin", JSON.stringify({ on: !c.pinned }));
  b.disabled = false;
  b.removeAttribute("aria-busy");
  if (!a.ok) {
    world.ctx.toast(refusal(a));
    return;
  }
  // The head says what the annex now has, read again whether or not the chat has a ticket.
  if (chatKey(world.now.route) === on) world.again();
}

/** The head of the chat on screen. */
function drawHead(world: World): Node[] | null {
  const d = world.ctx.document;
  const s = world.now;
  const r = s.route.chat;
  if (!r) {
    const top = html`<div class="obeya-topic-top"><h2 class="obeya-topic-title">New chat</h2></div>` as HTMLElement;
    return [top, html`<div class="obeya-topic-what"><span class="obeya-tag obeya-k-wizard">New</span></div>` as HTMLElement];
  }
  const c = s.chat;
  // A chat that could not be read says so where its title would be (hard rule 4).
  if (!c) return s.chatDown ? [html`<div class="obeya-topic-top"><h2 class="obeya-topic-title">${s.chatWhy}</h2></div>` as HTMLElement] : null;
  const h = headOf(c, world.row(ticketOfChat(c)), s.logHidden);
  const title = html`<h2 class="obeya-topic-title"></h2>` as HTMLElement;
  const named: (Node | string)[] = h.n !== null ? [numOf(d, h.n, h.epic, "obeya-num"), " ", h.title] : [h.title];
  if (h.n !== null) {
    const open = onPress(html`<button class="obeya-topic-open" type="button" title=${h.opens}></button>` as HTMLButtonElement, () => world.go({ ...world.now.route, view: "ticket" }, "push"));
    open.append(...named);
    title.append(open);
  } else title.append(...named);
  const top = html`<div class="obeya-topic-top"></div>` as HTMLElement;
  top.append(title);
  const corner = (cls: string, label: string, svg: string, fn: () => void, name = label): HTMLButtonElement => {
    const b = onPress(html`<button class=${"obeya-act " + cls} type="button" title=${name} aria-label=${label}></button>` as HTMLButtonElement, fn);
    b.append(icon(d, svg));
    return b;
  };
  if (h.logShow) top.append(corner("obeya-log-show", "Show the logbook", TRACKER_MARK, () => world.hideLog(false)));
  if (h.prio !== null) {
    const n = h.prio;
    top.append(corner("obeya-prio", "Prioritize #" + n, PRIO, () => world.go({ ...world.now.route, view: "milestones", plan: false }, "push"), "Prioritize #" + n + " in Milestones"));
  }
  if (h.own) {
    const word = c.pinned ? "Unpin" : "Pin to top";
    const pin = html`<button class=${"obeya-act" + (c.pinned ? " obeya-on" : "")} type="button" title=${word} aria-label=${word} aria-pressed=${String(c.pinned)}></button>` as HTMLButtonElement;
    pin.append(icon(d, PIN), html`<span class="obeya-al">${word}</span>` as HTMLElement);
    onPress(pin, () => void togglePin(world, c, pin));
    const x = onPress(html`<button class="obeya-act obeya-danger" type="button" title="Remove chat" aria-label="Remove chat"></button>` as HTMLButtonElement, () => void askRemove(world, c, h.epic ? null : h.n));
    x.append(icon(d, BIN), html`<span class="obeya-al">Remove chat</span>` as HTMLElement);
    top.append(pin, x);
  }
  const what = html`<div class="obeya-topic-what"></div>` as HTMLElement;
  if (h.wizard) what.append(html`<span class="obeya-tag obeya-k-wizard">New</span>` as HTMLElement);
  else what.append(html`<span class=${"obeya-tag " + (h.epic ? "obeya-k-epic" : "obeya-k-ticket")}>${h.epic ? "Epic" : "Ticket"}</span>` as HTMLElement);
  const ref = c.helper + "#" + c.cid;
  const who = onPress(html`<button class="obeya-chat-who" type="button" title="Copy this chat's id, to mention it in another chat"><span class="obeya-cw-bot">${c.helper}</span><span class="obeya-cw-id">${"#" + c.cid}</span></button>` as HTMLButtonElement, () => {
    const clip = d.defaultView?.navigator?.clipboard;
    const said = (): void => world.ctx.toast("Copy this to mention the chat: " + ref);
    if (!clip) return said();
    clip.writeText(ref).then(() => world.ctx.toast("Copied " + ref + ". Mention it in another chat to bring this one in."), said);
  });
  return [top, what, who];
}

/** The chat's head, drawn from the world as it stands. */
export function mountTopic(ctx: ViewCtx, find?: FindHeadSeam): void {
  const t = ctx.document.getElementById("obeya-topic");
  if (!t) return;
  if (find) seamsOf.set(ctx.document, find);
  const world = useWorld(ctx);
  createRoot(() => {
    insert(t, () => {
      world.seen();
      return drawHead(world);
    });
  });
}
