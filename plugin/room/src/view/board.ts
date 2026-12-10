// The board (U1): the Milestones view in the sheet, its three columns
// (current, next and the backlog), an epic framed as one and folded by a
// native details, the arrows, the release pickers and the held press that
// move a ticket or an epic, Auto release's proposal and its apply, and a
// card's way to its ticket's chat. The port of the prototype's board
// (index.html 4361 to 4617, boardCard 4986): the drawing is the
// prototype's, the world is the annex's. The releases and the tickets come
// only through the source; the release rules are industry's (Auto
// release, an epic as one, the cap of ten), so a plan is what POST
// /releases/plan answers and a move is what POST /releases/move takes,
// never a rule of the page's own. What cannot be read is shown as
// unreadable, never guessed (hard rule 4): the no-board state is U2's to
// draw, from the read this file hands it (boardRead).
//
// The address always names the view on screen: the board draws in the
// sheet only while the route says view=milestones, opens when a followed
// route says so, and closes when it says otherwise, clearing only what it
// drew. Opening pushes; a proposal and its end replace; Done and the close
// replace with no view; a card's title leaves the board in history and
// pushes the ticket's chat, as the prototype's leaveSheet.
import type { Route, ViewCtx } from "./types.js";
import type { Accessor } from "./solid.js";
import { createRoot, createSignal, html } from "./solid.js";
import { baseOf, followRoute, hrefRoute, routeFromLocation, writeRoute } from "./route.js";
import { DOWN, PLACES_UNREAD, minor } from "./text.js";
import { aimAt, clearDrop, endHold, holdToDrag, inPlace, settleDrag } from "./drag.js";
import type { Aim, Mover, SpotUnit } from "./drag.js";

// ---- The answers, as the annex gives them (crates/obeya/src/web/api.rs) ----

/** A unit's pin as it came: `{issue}` for a ticket, `{epic}` for an epic. Sent back as it came. */
type Pin = Record<string, unknown>;

interface RelTicket {
  issue: number;
  title?: string;
  stage?: string;
  urgent?: boolean;
  unread?: boolean;
}

interface RelUnit {
  pin: Pin;
  title?: string;
  frozen?: boolean;
  urgent?: boolean;
  tickets: RelTicket[];
}

interface RelSlot {
  slot: string;
  title?: string | null;
  units: RelUnit[];
}

interface LeftOut {
  issue: number;
  why?: string;
}

/** GET /releases, read whole. */
export interface Releases {
  slots: RelSlot[];
  basis?: string;
  left_out?: LeftOut[];
  leftOut?: LeftOut[];
  release?: unknown;
}

/** POST /releases/plan: the plan's board by slot, the board it was made on, and what it moves. */
interface Planned {
  board: Record<string, RelUnit[]>;
  basis: unknown;
  moved: number;
  urgent: number;
}

/** One row of /tickets, the fields the board reads. */
interface TicketRow {
  n: number;
  title?: string;
  stage?: string;
  urgent?: boolean;
  frozen?: boolean;
  unread?: boolean;
}

/**
 * The board's read of /releases, for U2 to draw the no-board state from:
 * still being read, read whole, a factory that plans none (industry's
 * words), or not readable now (the page's words).
 */
export type BoardRead =
  | { kind: "idle" }
  | { kind: "loading" }
  | { kind: "read"; releases: Releases }
  | { kind: "none"; said: string }
  | { kind: "unread"; said: string };

// ---- The page's own words and marks (the prototype's) ----

const SLOTS = ["current", "next", "backlog"] as const;
const PATCHES_ONLY = "The current release takes bugs and chores only.";
const AUTO_TITLE = "Propose a plan for the next release: urgent tickets first, then the rest in their order, up to ten open tickets";
const WAND =
  '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3 13 10 6M9 3.5V2M12.5 7H14M11.5 4.5l1-1M5.5 2.5l.5 1.5 1.5.5-1.5.5-.5 1.5L5 5l-1.5-.5L5 4z" stroke="currentColor" stroke-width="1.4" fill="none" stroke-linecap="round" stroke-linejoin="round"/></svg>';
const STACK =
  '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M8 2 14 5 8 8 2 5z" fill="currentColor"/><path d="M2.5 8 8 11l5.5-3M2.5 11 8 14l5.5-3" stroke="currentColor" stroke-width="1.4" fill="none" stroke-linecap="round" stroke-linejoin="round"/></svg>';
const SNOW =
  '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M8 1.5v13M2.4 4.75l11.2 6.5M2.4 11.25l11.2-6.5M6 2.8 8 4.5l2-1.7M6 13.2l2-1.7 2 1.7" stroke="currentColor" stroke-width="1.4" fill="none" stroke-linecap="round" stroke-linejoin="round"/></svg>';
const STAGES = ["idea", "queue", "plan", "build", "review", "stop", "ship"];
const WORDS: Record<string, string> = {
  unread: "unreadable",
  ship: "finished",
  build: "in progress",
  plan: "being blueprinted",
  queue: "waiting its turn",
  review: "being reviewed",
  stop: "paused",
  ask: "waiting on you",
  approve: "waiting for your go-ahead",
};
const words = (s: string): string => WORDS[s] ?? "at " + s;
/** A release's own stage word, for a ticket /tickets did not name. */
const FROM_RELEASE: Record<string, string> = { finished: "ship", underway: "build", review: "review", open: "queue" };
const ordinal = (k: number): string =>
  k + (k % 10 === 1 && k % 100 !== 11 ? "st" : k % 10 === 2 && k % 100 !== 12 ? "nd" : k % 10 === 3 && k % 100 !== 13 ? "rd" : "th");
/** The current release takes patches only: an epic never goes there, unless it is there already (D8). */
const epicTakes = (k: number, from: number): boolean => k !== 0 || from === 0;
const epicRefused = (e: number): string => "Epic #" + e + " goes to the next release or later: " + PATCHES_ONLY.charAt(0).toLowerCase() + PATCHES_ONLY.slice(1);
/** A unit's key: "e" and the epic's number, or "t" and the ticket's. */
const keyOf = (pin: Pin): string => (typeof pin.epic === "number" ? "e" + pin.epic : "t" + String(pin.issue));
const epicOfPin = (pin: Pin): number | null => (typeof pin.epic === "number" ? pin.epic : null);

/** The person's own choice of an epic folded or open, kept across drawings and openings. */
const EPIC_OPEN = new Map<number, boolean>();

// ---- One board per page ----

interface Board {
  ctx: ViewCtx;
  w: Window;
  d: Document;
  sheet: HTMLDialogElement;
  /** Whether the sheet shows the board: the one fact that says the board is open. */
  showing: boolean;
  rel: Releases | null;
  tickets: Map<number, TicketRow>;
  proposal: Planned | null;
  planning: boolean;
  save: "idle" | "saving" | "saved";
  /** The read under way; a later one makes an earlier one's answer stale. */
  gen: number;
  /** The unit each ticket drawn belongs to. */
  keys: Map<number, string>;
  aim: Aim | null;
  /** A move or an apply is out: the board's other moves wait their turn behind it. */
  moving: boolean;
  /** How many moves are out or waiting their turn. */
  pending: number;
  /** The last move in line: the next one waits for it. */
  queue: Promise<unknown>;
  /** The last read asked: a read it overtook waits for it. */
  reading: Promise<boolean>;
  /** The controls the move out took, given back once it is made. */
  locked: HTMLElement[];
  /** Which opening of the board this is: an answer asked in an earlier one is not shown in it. */
  opening: number;
}

const boards = new WeakMap<Document, Board>();
const drawnFns = new Set<(cols: HTMLElement[]) => void>();
const [readNow, setRead] = createSignal<BoardRead>({ kind: "idle" });

/**
 * The board's last read of the releases, reactive: what U2 draws the
 * no-board state from. It is the accessor itself, not a function that
 * makes one: call `boardRead()` inside an effect to read it and follow it.
 */
export const boardRead: Accessor<BoardRead> = () => readNow();

/**
 * What a move with no board to be made on says: the read's own words (the
 * factory down, or a factory that plans none), or that the releases cannot
 * be read. The arrows, a drop and the picker all say this one thing.
 */
const unreadSaid = (): string => {
  const r = readNow();
  return r.kind === "unread" || r.kind === "none" ? r.said : PLACES_UNREAD;
};

/**
 * Calls `fn` with the three columns after every drawing of the board's
 * releases (an empty list when there is no board to draw), so U2 draws its
 * release presses again into each column's head; returns the way to stop.
 * The placeholders shown while the releases are read are not a drawing of
 * them: they have no head, and `fn` is not called for them.
 * @param {(cols: HTMLElement[]) => void} fn
 */
export function onBoardDrawn(fn: (cols: HTMLElement[]) => void): () => void {
  drawnFns.add(fn);
  return () => {
    drawnFns.delete(fn);
  };
}

/**
 * The head of one board column, made if it is not there yet. U2 draws the
 * column's release press into what this returns; every drawing of the
 * board's releases keeps the column's head (its release's name, when and
 * how many open) as the column's first element. Call it on the columns
 * onBoardDrawn hands over, not on the placeholders.
 * @param {HTMLElement} col
 */
export function columnHead(col: HTMLElement): HTMLElement {
  let head = col.firstElementChild;
  if (!head) {
    head = col.ownerDocument.createElement("div");
    col.append(head);
  }
  return head as HTMLElement;
}

/**
 * Whether the board's page is gone: its sheet taken off the page, or its
 * window shut (a frame taken away, a test's window closed). An answer or a
 * timer that comes after that is let go: nothing is drawn, asked, said or
 * written to an address that is no longer there.
 */
const gone = (b: Board): boolean => !b.sheet.isConnected || !b.w.document;

/** The route the address reads now. Ask it only of a page that is not gone. */
const routeNow = (b: Board): Route => routeFromLocation(b.w.location, baseOf(b.d));
/**
 * Writes the route read now with `change` laid over it. The address is read
 * only here, after the page is known not to be gone, so no caller reads it
 * first; on a page that is gone nothing is read or written.
 */
const write = (b: Board, change: Partial<Route>, mode: "push" | "replace"): void => {
  if (!gone(b)) writeRoute(b.w.history, b.w.location, { ...routeNow(b), ...change }, mode, baseOf(b.d));
};

/** Marks a button busy with `label` until the returned call frees it. */
function busy(btn: HTMLButtonElement, label: string): () => void {
  const was = btn.innerHTML;
  btn.disabled = true;
  btn.setAttribute("aria-busy", "true");
  btn.textContent = label;
  return () => {
    if (!btn.isConnected) return;
    btn.removeAttribute("aria-busy");
    btn.disabled = false;
    btn.innerHTML = was;
  };
}

/** What a write the annex refused without words of its own says: not that the factory cannot be read. */
const NOT_TAKEN = "The factory did not take the change.";
// A move asked that this view cannot make says why itself, so no caller has to.
// A drop let go in place or under a proposal is no move asked, and says nothing.
const notMoved = (n: number, why: string): string => "#" + n + " was not moved: " + why + ".";
/**
 * A caller's word quoted short for a note: cut at 24 characters, never
 * inside one, and with no marks that turn the direction of the text, so
 * the note after the quote reads as written.
 */
const quoted = (word: string): string => {
  const chars = [...word.replace(/[\u200E\u200F\u202A-\u202E\u2066-\u2069]/g, "")];
  return JSON.stringify(chars.length > 24 ? chars.slice(0, 24).join("") + "…" : chars.join(""));
};
const noRelease = (n: number, ri: number): string => notMoved(n, "there is no " + (SLOTS[ri] ?? "such") + " release to take it");
const offBoard = (n: number): string => "#" + n + " is on no release the board can read, so it was not moved.";

/**
 * What an answer that was refused says: industry's words where it gave
 * them; else, for an ask nobody answered, that the factory cannot be read,
 * and for one refused, `refused`.
 */
function said(body: unknown, status: number, refused = DOWN): string {
  if (status === 0) return DOWN;
  if (body && typeof body === "object") {
    const o = body as Record<string, unknown>;
    for (const k of ["error", "said", "why"]) if (typeof o[k] === "string" && o[k]) return o[k] as string;
  }
  return refused;
}

const isObject = (v: unknown): v is Record<string, unknown> => !!v && typeof v === "object" && !Array.isArray(v);
const isTicket = (t: unknown): t is RelTicket => isObject(t) && typeof t.issue === "number";
const isUnit = (u: unknown): u is RelUnit => isObject(u) && isObject(u.pin) && Array.isArray(u.tickets) && u.tickets.every(isTicket);

function isReleases(v: unknown): v is Releases {
  if (!isObject(v) || !Array.isArray(v.slots)) return false;
  return v.slots.every((s: unknown) => isObject(s) && typeof s.slot === "string" && Array.isArray(s.units) && s.units.every(isUnit));
}

/** A plan's board read whole: each release it names is a list of units. */
function isPlanBoard(v: unknown): v is Record<string, RelUnit[]> {
  return isObject(v) && SLOTS.every((k) => v[k] === undefined || (Array.isArray(v[k]) && (v[k] as unknown[]).every(isUnit)));
}

/**
 * Reads the releases and the tickets again, and draws the board when it
 * shows. A read that a later one overtook waits for that one, so the board
 * is never older than the read its caller asked for. Says whether the
 * board holds an answer read at or after the call.
 */
async function readAll(b: Board): Promise<boolean> {
  let p = readOnce(b);
  b.reading = p;
  let fresh = await p;
  while (b.reading !== p) {
    p = b.reading;
    fresh = await p;
  }
  return fresh;
}

async function readOnce(b: Board): Promise<boolean> {
  const g = ++b.gen;
  if (gone(b)) return false;
  if (!b.rel) setRead({ kind: "loading" });
  const [rel, tix] = await Promise.all([b.ctx.source.get("/releases"), b.ctx.source.get("/tickets")]);
  if (g !== b.gen || gone(b)) return false;
  if (tix.ok && tix.body && typeof tix.body === "object") {
    const rows = (tix.body as { tickets?: TicketRow[] }).tickets;
    b.tickets = new Map((Array.isArray(rows) ? rows : []).filter((t) => t && typeof t.n === "number").map((t) => [t.n, t]));
  }
  if (rel.ok && isReleases(rel.body)) {
    b.rel = rel.body;
    setRead({ kind: "read", releases: rel.body });
  } else {
    b.rel = null;
    const planned = rel.body && typeof rel.body === "object" ? (rel.body as { planned?: unknown }).planned : undefined;
    if (rel.status === 404 && planned === false) setRead({ kind: "none", said: said(rel.body, rel.status) });
    else setRead({ kind: "unread", said: rel.status === 0 ? DOWN : PLACES_UNREAD });
  }
  if (b.showing) draw(b);
  return true;
}

// ---- The sheet: open, drawn, closed ----

/** The parts of the sheet the board draws, so a close clears only them. */
const mine = new WeakMap<Board, Node[]>();

function put(b: Board, ...nodes: Node[]): void {
  b.sheet.replaceChildren(...nodes);
  mine.set(b, nodes);
  settleDrag();
}

/** The head of the sheet: the view's name, what it says, and the close. */
function sheetHead(b: Board, lead: string, auto: HTMLElement | null): HTMLElement {
  const head = html`<div class="obeya-sheet-head"><div><h2 id="obeya-sheet-title">Milestones</h2><div class="obeya-sheet-meta">${lead}</div></div></div>` as HTMLElement;
  const close = html`<button class="obeya-close" type="button" aria-label="Close">×</button>` as HTMLButtonElement;
  close.addEventListener("click", () => closeSheet(b));
  if (auto) head.append(auto);
  head.append(close);
  return head;
}

/** The board while its releases are read: three columns of placeholders. */
function drawLoading(b: Board): void {
  const cols = html`<div class="obeya-board-cols"></div>` as HTMLElement;
  for (let i = 0; i < 3; i++) {
    const col = html`<div class="obeya-board-col"><div class="obeya-skel-wrap obeya-tall"></div></div>` as HTMLElement;
    const wrap = col.firstElementChild as HTMLElement;
    for (let k = 0; k < 7; k++) wrap.append(html`<div class="obeya-skel"></div>` as Node);
    cols.append(col);
  }
  const body = html`<div class="obeya-sheet-body obeya-board-body"></div>` as HTMLElement;
  body.append(cols);
  put(b, sheetHead(b, "Reading the releases…", null), body);
}

/**
 * Opens the board in the sheet, read afresh: the address is the caller's
 * to write. `plan` proposes Auto release's plan once it is read, as an
 * address with plan=auto asks.
 */
function show(b: Board, plan = false): void {
  b.opening++;
  b.proposal = null;
  b.planning = false;
  b.save = "idle";
  b.showing = true;
  b.sheet.classList.add("obeya-wide");
  drawLoading(b);
  if (!b.sheet.open) b.sheet.showModal();
  void readAll(b).then(() => {
    if (plan && b.showing && b.rel && !gone(b) && routeNow(b).plan) void propose(b, null);
  });
}

/** Takes the board off the sheet: any hold ends, what it drew goes, and the sheet closes. No address is written. */
function quiet(b: Board): void {
  b.opening++;
  b.showing = false;
  b.proposal = null;
  b.planning = false;
  // A read under way is not dropped: it draws nothing on a closed board,
  // and a move waiting its turn is made on what it read.
  endHold();
  b.sheet.classList.remove("obeya-wide");
  for (const n of mine.get(b) ?? []) if (n.parentNode === b.sheet) b.sheet.removeChild(n);
  mine.delete(b);
  if (b.sheet.open) b.sheet.close();
}

/** Done and the close: the board leaves the sheet and the address, with no step of its own. */
function closeSheet(b: Board): void {
  if (!b.showing || gone(b)) return;
  quiet(b);
  write(b, { view: null, plan: false }, "replace");
}

/**
 * A card's title: the board stays in history, and the ticket's chat is the
 * next step. The step is written first and the board then leaves the
 * sheet, so whatever hears the sheet shut reads the ticket's address,
 * never the board's, and no part takes the board's step out of history.
 */
function leaveTo(b: Board, n: number): void {
  write(b, { chat: { n }, view: null, plan: false, list: null, q: "", m: null }, "push");
  if (b.showing) quiet(b);
}

// ---- The board's model: the columns as the answers say them ----

interface Card {
  n: number;
  title: string;
  stage: string;
  urgent: boolean;
  frozen: boolean;
  done: boolean;
}

interface Unit {
  key: string;
  pin: Pin;
  epic: number | null;
  title: string;
  frozen: boolean;
  all: number;
  fin: number;
  cards: Card[];
}

interface Col {
  ri: number;
  slot: string;
  name: string;
  units: Unit[];
  done: Card[];
  all: Card[];
}

const nameOf = (b: Board, ri: number): string => {
  const s = b.rel?.slots.find((x) => x.slot === SLOTS[ri]);
  return s?.title || (ri === 0 ? "No release yet" : SLOTS[ri] ?? "");
};
/** The slot each unit is in now, as the releases last read say. */
function slotOfKey(b: Board, key: string): number {
  for (const s of b.rel?.slots ?? []) if (s.units.some((u) => keyOf(u.pin) === key)) return SLOTS.indexOf(s.slot as (typeof SLOTS)[number]);
  return -1;
}
function relUnit(b: Board, key: string): RelUnit | null {
  for (const s of b.rel?.slots ?? []) for (const u of s.units) if (keyOf(u.pin) === key) return u;
  return null;
}

function cardOf(b: Board, x: RelTicket): Card {
  const row = b.tickets.get(x.issue);
  const unread = !!(x.unread || row?.unread);
  const stage = unread ? "unread" : (row?.stage ?? FROM_RELEASE[x.stage ?? ""] ?? "queue");
  return {
    n: x.issue,
    title: row?.title ?? x.title ?? "",
    stage,
    urgent: !unread && !!(x.urgent || row?.urgent),
    frozen: !!row?.frozen && (stage === "plan" || stage === "build"),
    done: stage === "ship",
  };
}

function colsOf(b: Board): Col[] {
  return SLOTS.map((slot, ri) => {
    const src = b.proposal ? (b.proposal.board[slot] ?? []) : (b.rel?.slots.find((x) => x.slot === slot)?.units ?? []);
    const units: Unit[] = [];
    const done: Card[] = [];
    const all: Card[] = [];
    for (const u of src) {
      const key = keyOf(u.pin);
      const head = relUnit(b, key) ?? u;
      const cards = u.tickets.map((x) => cardOf(b, x));
      all.push(...cards);
      done.push(...cards.filter((c) => c.done));
      const open = cards.filter((c) => !c.done);
      const epic = epicOfPin(u.pin);
      const title = head.title ?? (epic !== null ? b.tickets.get(epic)?.title : undefined) ?? "";
      if (open.length) units.push({ key, pin: u.pin, epic, title, frozen: !!head.frozen, all: cards.length, fin: cards.length - open.length, cards: open });
    }
    return { ri, slot, name: nameOf(b, ri), units, done, all };
  });
}

/** The open units of a column as the releases last read say them, for a drop let go in place. */
function openUnits(b: Board, ri: number): SpotUnit[] {
  const s = b.rel?.slots.find((x) => x.slot === SLOTS[ri]);
  return (s?.units ?? [])
    .map((u) => ({ key: keyOf(u.pin), ns: u.tickets.map((x) => cardOf(b, x)).filter((c) => !c.done).map((c) => c.n) }))
    .filter((u) => u.ns.length > 0);
}

// ---- Moves: each saved as it is made, by the annex, one at a time ----

const hasSlot = (b: Board, ri: number): boolean => !!b.rel?.slots.some((s) => s.slot === SLOTS[ri]);

/**
 * Marks the board busy while a move is out. Auto release and the plan's
 * buttons are taken, since a plan is made on one board; the arrows and the
 * pickers stay live and say they are busy, since a move made with them
 * waits its turn and lands.
 */
function lockMoves(b: Board): void {
  for (const e of b.sheet.querySelectorAll<HTMLButtonElement | HTMLSelectElement>(".obeya-bc-btn, .obeya-bc-rel, .obeya-btn.obeya-auto, .obeya-plan-banner .obeya-btn")) {
    if (e.getAttribute("aria-busy") === "true") continue;
    const take = !e.matches(".obeya-bc-btn, .obeya-bc-rel");
    if (take && e.disabled) continue;
    if (take) e.disabled = true;
    e.setAttribute("aria-busy", "true");
    b.locked.push(e);
  }
}

/** Gives them back once the last move in line is made. */
function unlockMoves(b: Board): void {
  for (const e of b.locked) {
    if (!e.isConnected) continue;
    if (!e.matches(".obeya-bc-btn, .obeya-bc-rel")) (e as HTMLButtonElement).disabled = false;
    e.removeAttribute("aria-busy");
  }
  b.locked = [];
}

/**
 * Runs one write in line: a move asked while another is out waits its
 * turn, then is made on the board the one before it left, never on the
 * board both were asked on. Nothing is dropped: two quick presses both
 * land. A move asked when none is out starts at once.
 */
function oneAtATime(b: Board, fn: () => Promise<boolean>): Promise<boolean> {
  // A turn that comes once the page is gone makes no move.
  const turn = (): Promise<boolean> => (gone(b) ? Promise.resolve(false) : fn());
  const first = b.pending === 0;
  b.pending++;
  if (first) {
    b.moving = true;
    lockMoves(b);
  }
  const go = async (): Promise<boolean> => {
    try {
      return await turn();
    } finally {
      if (--b.pending === 0) {
        b.moving = false;
        unlockMoves(b);
      }
    }
  };
  const run = first ? go() : b.queue.then(go);
  b.queue = run.then(
    () => undefined,
    () => undefined,
  );
  return run;
}

function drawSave(b: Board): void {
  const e = b.d.getElementById("obeya-board-save");
  if (!e) return;
  e.classList.toggle("obeya-saving", b.save === "saving");
  e.textContent = b.save === "saving" ? "Saving…" : b.save === "saved" ? "✓ All changes saved" : "Changes are saved as you make them.";
}

/**
 * Moves the unit `key` into release `ri`, before the unit `before` (null
 * for the end), through the annex, on the board it was made on; then
 * reads the board again and says where it is, in the prototype's words.
 * An epic never goes into current (D8): that is said here, and nothing
 * is asked. Says whether it moved.
 */
function moveUnit(b: Board, key: string, ri: number, before: string | null, n: number): Promise<boolean> {
  return oneAtATime(b, () => moveNow(b, key, ri, before, n));
}

async function moveNow(b: Board, key: string, ri: number, before: string | null, n: number): Promise<boolean> {
  const u = relUnit(b, key);
  const to = SLOTS[ri];
  // A column whose release the read did not name takes nothing: its picker
  // offers it nowhere either. Each refusal is said here.
  if (!u || !to || !hasSlot(b, ri)) {
    b.ctx.toast(!b.rel ? unreadSaid() : !u ? offBoard(n) : noRelease(n, ri));
    return false;
  }
  const epic = epicOfPin(u.pin);
  if (epic !== null && !epicTakes(ri, slotOfKey(b, key))) {
    b.ctx.toast(epicRefused(epic));
    return false;
  }
  const others = (b.rel?.slots.find((x) => x.slot === to)?.units ?? []).filter((x) => keyOf(x.pin) !== key);
  const at = before === null ? -1 : others.findIndex((x) => keyOf(x.pin) === before);
  const ask: Record<string, unknown> = { pin: u.pin, to };
  if (at >= 0) ask.at = at;
  if (b.rel?.basis !== undefined) ask.basis = b.rel.basis;
  b.save = "saving";
  drawSave(b);
  const a = await b.ctx.source.request("POST", "/releases/move", JSON.stringify(ask));
  // On a page that is gone nothing is drawn or read again, but the save
  // state is left as the answer says, never "saving".
  if (gone(b)) {
    b.save = a.ok ? "saved" : "idle";
    return a.ok;
  }
  if (!a.ok) {
    b.save = "idle";
    drawSave(b);
    b.ctx.toast(said(a.body, a.status, NOT_TAKEN));
    // A board that changed meanwhile is read again, so the next move is made
    // on it, and so is one nobody answered, since the factory may have made
    // it; otherwise it is drawn again as it was read, so no picker shows a
    // release the ticket is not in.
    if (a.status === 409 || a.status === 0) await readAll(b);
    else draw(b);
    return false;
  }
  b.save = "saved";
  await readAll(b);
  if (gone(b)) return true;
  const open = (b.rel?.slots.find((x) => x.slot === to)?.units ?? []).flatMap((x) =>
    x.tickets
      .map((t) => cardOf(b, t))
      .filter((c) => !c.done)
      .map((c) => ({ key: keyOf(x.pin), n: c.n })),
  );
  const first = open.findIndex((c) => c.key === key);
  const place = (first < 0 ? open.length : first) + 1;
  const rel = minor(nameOf(b, ri));
  b.ctx.toast(
    epic !== null && u.tickets.length > 1
      ? "Epic #" + epic + " moved with its " + u.tickets.length + " tickets, since an epic ships as one. It is in " + rel + " now, starting " + ordinal(place) + " in line."
      : "#" + n + " is in " + rel + " now, " + ordinal(place) + " in line.",
  );
  return true;
}

/**
 * The arrows: a ticket, or its whole epic, one place past its neighbour on
 * the board as it is when its turn comes, so a second quick press moves it
 * one place further.
 */
function moveBy(b: Board, key: string, ri: number, dir: -1 | 1, n: number): void {
  void oneAtATime(b, async () => {
    const at = slotOfKey(b, key);
    const col = at >= 0 ? at : ri;
    const units = openUnits(b, col);
    const i = units.findIndex((u) => u.key === key);
    const j = i + dir;
    if (i < 0) {
      b.ctx.toast(b.rel ? offBoard(n) : unreadSaid());
      return false;
    }
    // A quick second press that finds its card at the end of the line says so.
    if (j < 0 || j >= units.length) {
      b.ctx.toast("#" + n + " is " + (dir < 0 ? "first" : "last") + " in line already.");
      return false;
    }
    const before = dir < 0 ? (units[j]?.key ?? null) : (units[i + 2]?.key ?? null);
    return moveNow(b, key, col, before, n);
  });
}

/** What the held unit `key` does when held, moved and let go. */
function mover(b: Board, key: string, n: number): Mover {
  return {
    lift: () => {
      b.aim = null;
    },
    over: (x, y) => {
      const from = slotOfKey(b, key);
      const epic = epicOfPin(relUnit(b, key)?.pin ?? {});
      b.aim = aimAt(b.sheet, x, y, key, { keyOf: (k) => b.keys.get(k) ?? null, refuses: (ri) => epic !== null && !epicTakes(ri, from) });
      // A column whose release the read did not name is no place to land.
      if (b.aim && !hasSlot(b, b.aim.ri)) {
        b.aim = null;
        clearDrop(b.sheet);
      }
    },
    drop: () => {
      const a = b.aim;
      if (!a || b.proposal || inPlace(openUnits(b, a.ri), key, a.before)) return;
      // A drop let go while a move is out waits its turn. When the turn comes,
      // the checks are made again on the board the earlier move left: a
      // proposal showing or a card now in place moves nothing, and a unit
      // it was aimed before that left the column is said, not guessed.
      void oneAtATime(b, async () => {
        const units = openUnits(b, a.ri);
        if (b.proposal || inPlace(units, key, a.before)) return false;
        if (a.before !== null && !units.some((u) => u.key === a.before)) {
          // A board that could not be read again has no units to find: the
          // read's own words are said, as the picker says them, not a change.
          b.ctx.toast(b.rel ? notMoved(n, "the board changed while it waited its turn") : unreadSaid());
          return false;
        }
        return moveNow(b, key, a.ri, a.before, n);
      });
    },
    end: () => {
      b.aim = null;
      clearDrop(b.sheet);
    },
  };
}

// ---- Auto release ----

async function propose(b: Board, btn: HTMLButtonElement | null): Promise<void> {
  if (b.planning || !b.showing) return;
  b.planning = true;
  const opening = b.opening;
  const free = btn ? busy(btn, "Planning…") : () => {};
  const a = await b.ctx.source.request("POST", "/releases/plan");
  free();
  // A plan asked in an earlier opening is not this one's, nor one for a page that is gone.
  if (opening !== b.opening || !b.showing || gone(b)) return;
  b.planning = false;
  const body = a.body as { plan?: { board?: unknown; basis?: unknown }; moved?: unknown; urgent?: unknown } | null;
  const board = body?.plan?.board;
  if (!a.ok || !isPlanBoard(board)) {
    // A plan that came but is not one cannot be read; one refused says why.
    b.ctx.toast(a.ok ? PLACES_UNREAD : said(a.body, a.status, PLACES_UNREAD));
    if (routeNow(b).plan) write(b, { plan: false }, "replace");
    return;
  }
  b.proposal = {
    board,
    basis: body?.plan?.basis ?? null,
    moved: typeof body?.moved === "number" ? body.moved : 0,
    urgent: typeof body?.urgent === "number" ? body.urgent : 0,
  };
  draw(b);
  write(b, { view: "milestones", plan: true }, "replace");
}

function applyPlan(b: Board, btn: HTMLButtonElement): Promise<boolean> {
  if (!b.proposal) return Promise.resolve(false);
  return oneAtATime(b, () => applyNow(b, btn));
}

async function applyNow(b: Board, btn: HTMLButtonElement): Promise<boolean> {
  const p = b.proposal;
  if (!p) return false;
  // Apply stays busy until the board it leaves is read, not only answered.
  const free = busy(btn, "Applying…");
  try {
    b.save = "saving";
    drawSave(b);
    const a = await b.ctx.source.request("POST", "/releases/apply", JSON.stringify({ basis: p.basis }));
    if (!b.showing || gone(b)) return a.ok;
    if (!a.ok) {
      b.save = "idle";
      drawSave(b);
      b.ctx.toast(said(a.body, a.status, NOT_TAKEN));
      if (a.status !== 409) return false;
    } else {
      b.save = "saved";
      const s = (a.body as { said?: unknown } | null)?.said;
      b.ctx.toast(typeof s === "string" && s ? s : "The plan is applied: " + p.moved + " tickets moved. The factory takes them in this order.");
    }
    b.proposal = null;
    write(b, { plan: false }, "replace");
    await readAll(b);
    return a.ok;
  } finally {
    free();
  }
}

// ---- The drawing (the prototype's drawBoard and boardCard) ----

function epicId(d: Document, n: number): HTMLElement {
  const s = d.createElement("span");
  s.className = "obeya-id obeya-epic-id";
  s.innerHTML = STACK;
  s.append("#" + n);
  s.title = "Epic #" + n + ", a group of tickets";
  return s;
}

function miniBar(cards: Card[]): HTMLElement {
  const by = (sts: string[]): number => cards.filter((c) => sts.includes(c.stage)).length;
  const segs: [string, number][] = [
    ["obeya-s-ship", by(["ship"])],
    ["obeya-s-build", by(["plan", "build", "review"])],
    ["obeya-s-queue", by(["queue"])],
    ["obeya-s-stop", by(["stop", "ask", "approve"])],
  ];
  const mini = html`<span class="obeya-mini obeya-big obeya-ms-bar" aria-hidden="true"></span>` as HTMLElement;
  for (const [cls, n] of segs) {
    if (!n) continue;
    const i = html`<i class=${cls}></i>` as HTMLElement;
    i.style.flex = String(n);
    mini.append(i);
  }
  return mini;
}

/** The release picker of a card or an epic: the releases it may go to, the one it is in chosen. */
function releasePick(b: Board, label: string, ri: number, epic: boolean, go: (k: number) => void): HTMLSelectElement {
  const sel = html`<select class=${"obeya-bc-rel" + (epic ? " obeya-bg-rel" : "")} aria-label=${label}></select>` as HTMLSelectElement;
  SLOTS.forEach((slot, k) => {
    if (!b.rel?.slots.some((s) => s.slot === slot)) return;
    if (epic && !epicTakes(k, ri)) return;
    sel.append(html`<option value=${String(k)}>${minor(nameOf(b, k))}</option>` as Node);
  });
  sel.value = String(ri);
  sel.addEventListener("change", () => go(Number(sel.value)));
  return sel;
}

function titleButton(b: Board, c: Card): HTMLButtonElement {
  const t = html`<button class="obeya-bc-title" type="button"><span class="obeya-id">${"#" + c.n}</span><span class="obeya-t">${c.title}</span></button>` as HTMLButtonElement;
  t.addEventListener("click", () => leaveTo(b, c.n));
  return t;
}

function boardCard(b: Board, c: Card, u: Unit, ri: number, rank: number, firstUnit: boolean, lastUnit: boolean): HTMLElement {
  const preview = !!b.proposal;
  const from = slotOfKey(b, u.key);
  const moved = preview && from >= 0 && from !== ri;
  const stageCls = "obeya-s-" + (STAGES.includes(c.stage) ? c.stage : "other");
  const cls =
    "obeya-board-card " +
    stageCls +
    (c.stage === "review" ? " obeya-almost" : "") +
    (u.frozen ? " obeya-frozen-card" : "") +
    (moved ? " obeya-moved" : "");
  const li = html`<li class=${cls}><span class="obeya-bc-rank">${String(rank)}</span><div class="obeya-bc-main"><div class="obeya-bc-meta"><span class="obeya-bc-state">${c.stage === "review" ? "✓ Ready to merge" : words(c.stage)}</span></div></div></li>` as HTMLElement;
  li.dataset.obeyaN = String(c.n);
  const main = li.querySelector(".obeya-bc-main") as HTMLElement;
  const meta = li.querySelector(".obeya-bc-meta") as HTMLElement;
  main.prepend(titleButton(b, c));
  if (c.urgent) meta.append(html`<span class="obeya-bc-urgent">Urgent</span>` as Node);
  if (c.frozen) {
    const fz = html`<span class="obeya-bc-frozen"></span>` as HTMLElement;
    fz.innerHTML = SNOW;
    fz.append("Frozen while " + (c.stage === "plan" ? "blueprinted" : "built"));
    meta.append(fz);
  }
  if (moved) meta.append(html`<span class="obeya-bc-from">${"from " + minor(nameOf(b, from))}</span>` as Node);
  const ctl = html`<div class="obeya-bc-ctl"></div>` as HTMLElement;
  const who = u.epic !== null ? "epic #" + u.epic : "#" + c.n;
  const up = html`<button class="obeya-bc-btn" type="button" aria-label=${"Move " + who + " up"}>↑</button>` as HTMLButtonElement;
  up.disabled = firstUnit;
  up.addEventListener("click", () => moveBy(b, u.key, ri, -1, c.n));
  const down = html`<button class="obeya-bc-btn" type="button" aria-label=${"Move " + who + " down"}>↓</button>` as HTMLButtonElement;
  down.disabled = lastUnit;
  down.addEventListener("click", () => moveBy(b, u.key, ri, 1, c.n));
  ctl.append(up, down);
  // In an epic, the release is the epic's, chosen on its head.
  if (u.epic === null) ctl.append(releasePick(b, "Release of #" + c.n, ri, false, (k) => void moveUnit(b, u.key, k, null, c.n)));
  if (preview) ctl.hidden = true;
  li.append(ctl);
  if (!preview) holdToDrag(li, (t) => t.closest(".obeya-board-card") === li, mover(b, u.key, c.n));
  return li;
}

function epicGroup(b: Board, u: Unit, ri: number, cards: HTMLElement[]): HTMLElement {
  const preview = !!b.proposal;
  const n = u.epic as number;
  const g = html`<li class="obeya-board-group"><details class="obeya-bg"><summary class="obeya-bg-head"></summary><ol class="obeya-bg-list"></ol></details></li>` as HTMLElement;
  const fold = g.querySelector("details") as HTMLDetailsElement;
  const head = g.querySelector("summary") as HTMLElement;
  // Held by its head, the whole epic drags; a card in it drags itself.
  if (!preview) holdToDrag(g, (t) => !t.closest(".obeya-board-card") && t.closest(".obeya-board-group") === g, mover(b, u.key, u.cards[0]?.n ?? n));
  // An epic folds to its head (a native details). The person's own choice
  // holds; otherwise the column decides once it is drawn. A toggle event
  // comes later and may stand for several changes, so it is the person's
  // when the state differs from what the board last asked for.
  fold.dataset.obeyaEpic = String(n);
  fold.open = EPIC_OPEN.has(n) ? (EPIC_OPEN.get(n) as boolean) : true;
  fold.dataset.obeyaWant = String(fold.open);
  fold.addEventListener("toggle", () => {
    if (String(fold.open) !== fold.dataset.obeyaWant) {
      EPIC_OPEN.set(n, fold.open);
      fold.dataset.obeyaWant = String(fold.open);
    }
  });
  const ships = "ships as one" + (u.fin ? " · " + u.fin + " of " + u.all + " finished" : "");
  const count = u.cards.length + (u.cards.length === 1 ? " ticket" : " tickets");
  head.append(epicId(b.d, n), html`<b>${u.title}</b>` as Node, html`<span>${ships}</span>` as Node, html`<span class="obeya-bg-count">${count}</span>` as Node);
  if (!preview) {
    // An epic never goes into current, which takes patches only, unless it is there (D8).
    const es = releasePick(b, "Release of epic #" + n, ri, true, (k) => void moveUnit(b, u.key, k, null, u.cards[0]?.n ?? n));
    es.addEventListener("click", (e) => {
      e.stopPropagation();
      e.preventDefault();
    });
    es.addEventListener("mousedown", (e) => e.stopPropagation());
    head.append(es);
  }
  (g.querySelector(".obeya-bg-list") as HTMLElement).append(...cards);
  return g;
}

function leftOutLine(b: Board): HTMLElement | null {
  const l = b.rel?.left_out ?? b.rel?.leftOut;
  if (!Array.isArray(l) || !l.length) return null;
  const p = html`<p class="obeya-no-comments">${l.length + " ticket" + (l.length > 1 ? "s" : "") + " cannot be read now: "}</p>` as HTMLElement;
  l.forEach((x, i) => {
    if (i) p.append(", ");
    const r: Route = { chat: { n: x.issue }, view: null, plan: false, list: null, q: "", m: null };
    const base = baseOf(b.d);
    const a = html`<a class="obeya-ref-chip obeya-ticket" href=${base ? base + hrefRoute(r) : "#" + hrefRoute(r)}>${"#" + x.issue}</a>` as HTMLAnchorElement;
    if (x.why) a.title = x.why;
    a.addEventListener("click", (e) => {
      e.preventDefault();
      leaveTo(b, x.issue);
    });
    p.append(a);
  });
  return p;
}

/** No board to draw (none planned, or unreadable): the head alone, and an empty body U2 draws into. */
function drawNoBoard(b: Board): void {
  const body = html`<div class="obeya-sheet-body obeya-board-body"></div>` as HTMLElement;
  put(b, sheetHead(b, "", null), body);
  for (const fn of [...drawnFns]) fn([]);
}

function draw(b: Board): void {
  if (!b.showing || gone(b)) return;
  if (!b.rel) return drawNoBoard(b);
  const keep = b.sheet.querySelector(".obeya-board-cols");
  const scroll = keep ? [...keep.querySelectorAll(".obeya-board-list")].map((x) => x.scrollTop) : [];
  const preview = !!b.proposal;
  const lead =
    (b.rel.slots.some((s) => s.slot === "current") ? "Current release: " + nameOf(b, 0) + ", which takes patches. " : "") +
    "Drag tickets to set their order: it is the order the factory works in. An epic moves and ships as one. New tickets join the backlog, " +
    nameOf(b, 2) +
    ", at the end.";
  const auto = html`<button class="obeya-btn obeya-auto" type="button"></button>` as HTMLButtonElement;
  auto.innerHTML = WAND;
  auto.append("Auto release");
  auto.title = AUTO_TITLE;
  auto.disabled = preview || b.planning;
  auto.addEventListener("click", () => void propose(b, auto));
  const head = sheetHead(b, lead, auto);
  let banner: HTMLElement | null = null;
  if (b.proposal) {
    const { moved, urgent } = b.proposal;
    const rest = moved
      ? " " +
        (urgent ? urgent + " urgent ticket" + (urgent === 1 ? " goes" : "s go") + " first; the" : "The") +
        " rest follow in their order, into the next release while it has room for ten. The current release stays as it is, and so does work under way. Nothing is saved until you apply."
      : " Nothing would move.";
    banner = html`<div class="obeya-plan-banner"><p><b>${moved ? "Auto release proposes " + moved + " moves." : "Everything is already in place."}</b>${rest}</p></div>` as HTMLElement;
    const cancel = html`<button class="obeya-btn" type="button">Cancel</button>` as HTMLButtonElement;
    cancel.addEventListener("click", () => {
      b.proposal = null;
      draw(b);
      write(b, { plan: false }, "replace");
    });
    const apply = html`<button class="obeya-btn obeya-primary" type="button">Apply plan</button>` as HTMLButtonElement;
    apply.disabled = !moved;
    apply.addEventListener("click", () => void applyPlan(b, apply));
    banner.append(cancel, apply);
  }
  const cols = html`<div class=${"obeya-board-cols" + (preview ? " obeya-previewing" : "")}></div>` as HTMLElement;
  const colEls: HTMLElement[] = [];
  b.keys = new Map();
  for (const c of colsOf(b)) {
    const open = c.units.reduce((k, u) => k + u.cards.length, 0);
    const col = html`<section class="obeya-board-col" aria-label=${c.name}><div class="obeya-ms-top"><h3>${c.name}</h3><span class="obeya-ms-when">${c.slot}</span><span class="obeya-ms-count">${open + " open"}</span></div></section>` as HTMLElement;
    const list = html`<ol class="obeya-board-list"></ol>` as HTMLElement;
    // An epic's open tickets sit together in a frame: they move and ship as one.
    let rank = 0;
    c.units.forEach((u, ui) => {
      for (const x of u.cards) b.keys.set(x.n, u.key);
      const cards = u.cards.map((x) => boardCard(b, x, u, c.ri, ++rank, ui === 0, ui === c.units.length - 1));
      if (u.epic === null) list.append(...cards);
      else list.append(epicGroup(b, u, c.ri, cards));
    });
    if (!open) list.append(html`<li class="obeya-board-empty">Drop a ticket here</li>` as Node);
    list.dataset.obeyaRi = String(c.ri);
    col.append(miniBar(c.all));
    if (c.ri === 0) {
      const why = html`<p class="obeya-board-why" role="status">${PATCHES_ONLY}</p>` as HTMLElement;
      why.hidden = true;
      col.append(why);
    }
    col.append(list);
    // Finished tickets stay in sight, in the "almost done" green, under the open ones.
    if (c.done.length) {
      list.append(html`<li class="obeya-board-sep">${"Finished · " + c.done.length}</li>` as Node);
      for (const x of c.done) {
        const li = html`<li class="obeya-board-card obeya-done"><span class="obeya-bc-rank">✓</span><div class="obeya-bc-main"><div class="obeya-bc-meta"><span class="obeya-bc-state">✓ Finished</span></div></div></li>` as HTMLElement;
        (li.querySelector(".obeya-bc-main") as HTMLElement).prepend(titleButton(b, x));
        list.append(li);
      }
    }
    cols.append(col);
    colEls.push(col);
  }
  const body = html`<div class="obeya-sheet-body obeya-board-body"></div>` as HTMLElement;
  if (banner) body.append(banner);
  const lo = leftOutLine(b);
  if (lo) body.append(lo);
  body.append(cols);
  const foot = html`<div class="obeya-sheet-foot"><span class="obeya-off obeya-save-state" id="obeya-board-save"></span></div>` as HTMLElement;
  const done = html`<button class="obeya-btn" type="button">Done</button>` as HTMLButtonElement;
  done.addEventListener("click", () => closeSheet(b));
  foot.append(done);
  put(b, head, body, foot);
  drawSave(b);
  // A drawing made while a move is out keeps its ways to move held too.
  if (b.moving) lockMoves(b);
  // A column whose tickets all fit shows its epics open; one that does not
  // starts with them folded. An epic the person opened or folded keeps that.
  for (const l of b.sheet.querySelectorAll<HTMLElement>(".obeya-board-list")) {
    const folds = [...l.querySelectorAll<HTMLDetailsElement>("details.obeya-bg")].filter((x) => !EPIC_OPEN.has(Number(x.dataset.obeyaEpic)));
    if (folds.length && l.scrollHeight > l.clientHeight + 1) {
      for (const x of folds) {
        x.dataset.obeyaWant = "false";
        x.open = false;
      }
    }
  }
  b.sheet.querySelectorAll(".obeya-board-list").forEach((x, i) => {
    x.scrollTop = scroll[i] ?? 0;
  });
  for (const fn of [...drawnFns]) fn(colEls);
}

// ---- The seams other units call ----

function boardOf(ctx: ViewCtx): Board | null {
  return boards.get(ctx.document) ?? null;
}

/**
 * Opens the Milestones view (the prototype's showMilestonesView): the
 * board in the sheet, read afresh, and its address pushed. U2's "Open the
 * Milestones view" calls this.
 * @param {ViewCtx} ctx
 */
export function openBoard(ctx: ViewCtx): void {
  const b = boardOf(ctx);
  if (!b || gone(b)) return;
  show(b);
  write(b, { view: "milestones", plan: false }, "push");
}

/** Closes the board as Done does: U2's no-board state has a Done of its own. @param {ViewCtx} ctx */
export function closeBoard(ctx: ViewCtx): void {
  const b = boardOf(ctx);
  if (b) closeSheet(b);
}

/**
 * Prioritize (the prototype's, 4384 to 4401): the whole Milestones view
 * opens at the ticket, whose card is scrolled to the middle of its column
 * and wiggles, so it is quick to find; or at an epic, whose group is
 * unfolded and found so.
 * @param {ViewCtx} ctx @param {number} n @param {boolean} [epic]
 */
export function prioritize(ctx: ViewCtx, n: number, epic = false): void {
  const b = boardOf(ctx);
  if (!b || gone(b)) return;
  openBoard(ctx);
  const until = Date.now() + 4000;
  const find = (): void => {
    const card = b.showing
      ? epic
        ? (b.sheet.querySelector(`details.obeya-bg[data-obeya-epic="${n}"]`)?.closest<HTMLElement>(".obeya-board-group") ?? null)
        : b.sheet.querySelector<HTMLElement>(`.obeya-board-card[data-obeya-n="${n}"]`)
      : null;
    if (gone(b)) return;
    if (!card) {
      if (b.showing && Date.now() < until) b.w.requestAnimationFrame(find);
      return;
    }
    const still = !!b.w.matchMedia?.("(prefers-reduced-motion: reduce)")?.matches;
    const fold = epic ? card.querySelector("details.obeya-bg") : card.closest("details.obeya-bg");
    if (fold && !(fold as HTMLDetailsElement).open) (fold as HTMLDetailsElement).open = true;
    card.scrollIntoView({ block: "center", inline: "nearest", behavior: still ? "auto" : "smooth" });
    card.classList.add("obeya-found");
    const title = card.querySelector<HTMLElement>(epic ? "summary" : ".obeya-bc-title");
    title?.focus({ preventScroll: true });
    if (!still) {
      setTimeout(
        () =>
          !gone(b) &&
          card.animate?.(
            [
              { transform: "rotate(0)" },
              { transform: "rotate(-2.5deg)" },
              { transform: "rotate(2.5deg)" },
              { transform: "rotate(-2deg)" },
              { transform: "rotate(2deg)" },
              { transform: "rotate(-1deg)" },
              { transform: "rotate(0)" },
            ],
            { duration: 650, iterations: 2, easing: "ease-in-out" },
          ),
        350,
      );
    }
    setTimeout(() => !gone(b) && card.classList.remove("obeya-found"), 3200);
  };
  find();
}

/**
 * Moves ticket `n`, or epic `n`, with its whole epic, to the end of a
 * release (a slot word, "current", "next" or "backlog", or its place in
 * that order), as the release picker does; the release rule for epics is
 * this file's, in one place. U5's picker in the ticket's presses calls
 * this. A move asked while another is out waits its turn, and the promise
 * settles once it is made or refused; it says whether it moved. Every
 * refusal has been said in a note already, save one on a page that is gone
 * (its sheet taken off the page or its window shut), which is refused with
 * nothing said, since there is no page to say it on. It reads the releases
 * in its own turn, so it moves on the board as it is then.
 * @param {ViewCtx} ctx @param {number} n @param {string | number} release
 */
export async function moveTo(ctx: ViewCtx, n: number, release: string | number): Promise<boolean> {
  const b = boardOf(ctx);
  if (!b) {
    ctx.toast(notMoved(n, "the board is not on this page"));
    return false;
  }
  if (gone(b)) return false;
  const ri = typeof release === "number" ? release : SLOTS.indexOf(release as (typeof SLOTS)[number]);
  if (!Number.isInteger(ri) || ri < 0 || ri >= SLOTS.length) {
    ctx.toast(notMoved(n, quoted(String(release)) + " is not a release"));
    return false;
  }
  return oneAtATime(b, async () => {
    // Read now, in this move's own turn: the board may have been closed
    // long since, and a move is made on the releases as they are. A read
    // overtaken by another waits for that one, so it is never older.
    let fresh = await readAll(b);
    for (let i = 0; !fresh && !gone(b) && i < 2; i++) fresh = await readAll(b);
    if (gone(b)) return false;
    if (!fresh || !b.rel) {
      // What cannot be read is said, never guessed: no move is made on it.
      b.ctx.toast(unreadSaid());
      return false;
    }
    let key: string | null = null;
    for (const s of b.rel.slots) {
      for (const u of s.units) if (u.pin.epic === n || u.tickets.some((t) => t.issue === n)) key = keyOf(u.pin);
    }
    if (!key) {
      b.ctx.toast(offBoard(n));
      return false;
    }
    return moveNow(b, key, ri, null, n);
  });
}

export function mountBoard(ctx: ViewCtx): void {
  const d = ctx.document;
  const w = d.defaultView;
  const sheet = d.getElementById("obeya-sheet") as HTMLDialogElement | null;
  if (!w || !sheet) return;
  // A Solid root of its own (AGENTS.md) for the board's listeners. The
  // board's read (boardRead) is a signal of the module, one for the page,
  // since U2 reads it without a context.
  createRoot(() => {
    const b: Board = {
      ctx,
      w,
      d,
      sheet,
      showing: false,
      rel: null,
      tickets: new Map(),
      proposal: null,
      planning: false,
      save: "idle",
      gen: 0,
      keys: new Map(),
      aim: null,
      moving: false,
      pending: 0,
      queue: Promise.resolve(),
      reading: Promise.resolve(true),
      locked: [],
      opening: 0,
    };
    boards.set(d, b);
    // Closing the sheet by Escape takes the board out of the address.
    sheet.addEventListener("close", () => {
      if (!b.showing || sheet.open || gone(b)) return;
      quiet(b);
      write(b, { view: null, plan: false }, "replace");
    });
    sheet.addEventListener("click", (e) => {
      if (e.target === sheet && b.showing) closeSheet(b);
    });
    // The address is followed: a step back or forward, or another part's
    // write, opens or closes the board as it says.
    followRoute(w, (r) => {
      if (gone(b)) return;
      if (r.view === "milestones") {
        if (!b.showing) show(b, r.plan);
        else if (r.plan && !b.proposal && b.rel) void propose(b, null);
        else if (!r.plan && b.proposal) {
          b.proposal = null;
          draw(b);
        }
      } else if (b.showing) quiet(b);
    });
    const r = routeNow(b);
    if (r.view === "milestones") show(b, r.plan);
  });
}
