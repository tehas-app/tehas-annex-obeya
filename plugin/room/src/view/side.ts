// The side (U3): its chats, its attention and its pins. U0 laid down the
// one part the first view must show, the "Needs you" list, from the
// person's own state; this unit adds the chats pane, the tickets pane,
// the pins on each chat's row, and the world the side, the lists, the
// search and the menus read: the person's chats, pins, anchors and recent
// tickets from /state, the tickets from /tickets and the releases from
// /releases, each read once through the source and kept here, local to
// these parts (the store holds the first view's fields only). What
// cannot be read is said so, never shown as an empty list (hard rule 4).
// Every part draws with Solid (the kit's html template, AGENTS.md); a
// press is a native listener, as the kit delegates a click only for a
// tree it renders as a whole.
import type { NeedRow, Route, ViewCtx, Answer } from "./types.js";
import { createEffect, createRoot, createSignal, html, insert } from "./solid.js";
import { baseOf, followRoute, routeFromLocation, writeRoute } from "./route.js";
import { DOWN, NOTHING_NEEDS, PLACES_UNREAD, doneOf, short, staysOf } from "./text.js";

/** How many rows a column shows before its "all" button (the prototype's SHOWN). */
export const SHOWN = 7;
/** How many chats may be pinned to the top (the prototype's PINS_MAX). */
export const PINS_MAX = 5;

// ---- The world these parts read ----

/** One of the person's chats, as /state says it. */
export interface Chat {
  cid: string;
  helper?: string;
  title?: string | null;
  kind: string;
  ticket?: number | null;
  draft?: string;
  filed?: number | null;
  joined?: boolean;
  pinned?: boolean;
  unread?: string | null;
  busy?: boolean;
  waiting?: boolean;
  at: number;
}

/** One ticket, as /tickets says it: the fields the lists and menus read. */
export interface TicketRow {
  n: number;
  title: string;
  stage: string | null;
  kind?: string;
  epic?: number | null;
  isEpic?: boolean;
  release?: string | null;
}

/** One release, as /releases names it. */
export interface Slot {
  slot: string;
  title?: string | null;
  units?: { tickets?: { issue: number }[] }[];
}

/** How a read stands: out, read, or unreadable with what to say. */
export type Read = "idle" | "loading" | "ready" | "down";

export interface World {
  state: Read;
  chats: Chat[];
  pins: string[];
  anchors: { tasks: boolean; milestones: boolean };
  recent: { n: number; at: number }[];
  readable: boolean;
  /** What the person is told in the place of an empty list of chats, "" when nothing. */
  notice: string;
  tickets: Read;
  list: TicketRow[];
  placesUnread: boolean;
  leftOut: { issue: number; why: string }[];
  releases: Read;
  slots: Slot[];
  releasesSaid: string;
  /** The chats removed on this page, which no search hit may name again. */
  gone: string[];
  /** The chat or ticket the address names. */
  cur: { cid?: string; n?: number };
}

export const world: World = {
  state: "idle",
  chats: [],
  pins: [],
  anchors: { tasks: false, milestones: false },
  recent: [],
  readable: true,
  notice: "",
  tickets: "idle",
  list: [],
  placesUnread: false,
  leftOut: [],
  releases: "idle",
  slots: [],
  releasesSaid: "",
  gone: [],
  cur: {},
};

const [tick, setTick] = createSignal(0);
/** Read inside a drawing: it draws again whenever the world changes. */
export const worldTick = tick;
/** Tells the drawings the world changed. */
export const bump = (): void => {
  setTick((t: number) => t + 1);
};

/** The answer's own words, when it carries an error, else the fallback. */
export function said(a: Answer, fallback: string): string {
  const b = a.body as { error?: unknown } | null;
  return b && typeof b === "object" && typeof b.error === "string" && b.error ? b.error : fallback;
}

/** A chat as the side can draw it: an object with its id; any other entry is left out. */
const isChat = (c: unknown): c is Chat => !!c && typeof c === "object" && typeof (c as { cid?: unknown }).cid === "string";

let stateRead: Promise<void> | null = null;
let ticketsRead: Promise<void> | null = null;
let releasesRead: Promise<void> | null = null;
/** Counts the reads of the state, so only the latest one is kept. */
let stateTurn = 0;
/** The context the state was last read through, so the chats can be read again before the side mounts. */
let readCtx: ViewCtx | null = null;

/** The person's chats, pins, anchors and recent tickets, read once. */
export function needState(ctx: ViewCtx): Promise<void> {
  readCtx = ctx;
  if (stateRead) return stateRead;
  world.state = "loading";
  const mine = ++stateTurn;
  stateRead = ctx.source.get("/state").then((a) => {
    // A read sent before a reloadChats is out of date: the later one answers.
    if (mine !== stateTurn) return;
    const b = a.body as Partial<{ chats: Chat[]; pins: string[]; anchors: { tasks?: boolean; milestones?: boolean }; recent: { n: number; at: number }[]; readable: boolean; notice: string }> | null;
    if (a.ok && b && typeof b === "object") {
      world.chats = Array.isArray(b.chats) ? b.chats.filter(isChat) : [];
      world.pins = Array.isArray(b.pins) ? b.pins.filter((x): x is string => typeof x === "string") : [];
      world.anchors = { tasks: !!b.anchors?.tasks, milestones: !!b.anchors?.milestones };
      world.recent = Array.isArray(b.recent) ? b.recent : [];
      world.readable = b.readable !== false;
      world.notice = typeof b.notice === "string" ? b.notice : "";
      world.state = "ready";
    } else world.state = "down";
    bump();
  });
  return stateRead;
}

/** The tickets, read once. */
export function needTickets(ctx: ViewCtx): Promise<void> {
  if (ticketsRead) return ticketsRead;
  world.tickets = "loading";
  ticketsRead = ctx.source.get("/tickets").then((a) => {
    const b = a.body as Partial<{ tickets: TicketRow[]; places_unread: boolean; left_out: { issue: number; why: string }[] }> | null;
    if (a.ok && b && typeof b === "object") {
      world.list = Array.isArray(b.tickets) ? b.tickets : [];
      world.placesUnread = !!b.places_unread;
      world.leftOut = Array.isArray(b.left_out) ? b.left_out : [];
      world.tickets = "ready";
    } else world.tickets = "down";
    bump();
  });
  return ticketsRead;
}

/** The releases, read once; what cannot be read keeps the server's words. */
export function needReleases(ctx: ViewCtx): Promise<void> {
  if (releasesRead) return releasesRead;
  world.releases = "loading";
  releasesRead = ctx.source.get("/releases").then((a) => {
    const b = a.body as Partial<{ slots: Slot[] }> | null;
    if (a.ok && b && typeof b === "object" && Array.isArray(b.slots)) {
      world.slots = b.slots;
      world.releases = "ready";
    } else {
      world.releases = "down";
      // A factory that plans none says so in its words; any other is unreadable.
      world.releasesSaid = a.status === 404 ? said(a, DOWN) : PLACES_UNREAD;
    }
    bump();
  });
  return releasesRead;
}

let sideCtx: ViewCtx | null = null;
/** What a part does when the chats are read again: the search asks its words again. */
const againers = new Set<() => void>();

/** Lets a part follow reloadChats; it hands back how to stop. */
export function onChatsAgain(fn: () => void): () => void {
  againers.add(fn);
  return () => {
    againers.delete(fn);
  };
}

/**
 * The account menu's hook, found by its name: reads the chats again
 * after a clearing, so the side and the pins follow, and the search
 * asks its words again, so no hit names a chat that is gone. Before
 * any part has read the state, the next read is a fresh one anyway.
 */
export function reloadChats(): void {
  stateRead = null;
  const ctx = sideCtx ?? readCtx;
  if (ctx) void needState(ctx);
  for (const fn of againers) fn();
}

/** The tour's quiet hook, found by its name: shows the side or hides it, as its toggle does, writing no address. */
export function showSide(on: boolean): void {
  const d = sideCtx?.document ?? (typeof document === "undefined" ? null : document);
  if (!d) return;
  d.body?.classList.toggle("obeya-side-open", on);
  d.getElementById("obeya-side-toggle")?.setAttribute("aria-expanded", String(on));
}

/** Forgets what was read and who followed a clearing, so the next part to ask reads again (a new load, or a test's). */
export function forgetWorld(): void {
  stateRead = ticketsRead = releasesRead = null;
  // A read of the state that is still out belongs to the world forgotten.
  stateTurn++;
  // The parts that followed a clearing belong to the world forgotten too.
  againers.clear();
  Object.assign(world, { state: "idle", chats: [], pins: [], anchors: { tasks: false, milestones: false }, recent: [], readable: true, notice: "", tickets: "idle", list: [], placesUnread: false, leftOut: [], releases: "idle", slots: [], releasesSaid: "", gone: [], cur: {} });
  bump();
}

// ---- The words a chat and a ticket read as (the 1.x chat and stage words) ----

/** A chat that shapes a new ticket, not yet about one. */
export const isWizard = (c: Chat): boolean => c.kind === "wizard";
/** A chat's title, with its ticket's number. */
export const chatTitle = (c: Chat | undefined): string =>
  (c && !isWizard(c) && c.ticket ? "#" + c.ticket + " " : "") + ((c && c.title) || "New chat");
/** A chat's kind and the class it wears. */
export const chatKind = (c: Chat): [string, string] =>
  c.kind === "epic" ? ["Epic", "obeya-k-epic"] : c.kind === "ticket" ? ["Ticket", "obeya-k-ticket"] : ["New ticket", "obeya-k-wizard"];
/** How a chat stands, in a few words. */
export function chatState(c: Chat): string {
  if (c.waiting) return "Waiting on your choice";
  if (!isWizard(c)) return c.kind === "epic" ? "About an epic" : "About a ticket";
  return c.filed ? (c.joined ? "Filed into #" : "Filed #") + c.filed : c.draft === "kept" ? "Draft kept" : c.title ? "In progress" : "New chat";
}
/** The chats the side lists: named, about a ticket, or the one in view. */
export const listed = (): Chat[] => world.chats.filter((c) => c.title || !isWizard(c) || c.cid === world.cur.cid);

/** The stages in order, with the names Tasks gives them. */
export const STAGES: [string, string][] = [["idea", "Idea"], ["queue", "Queued"], ["plan", "Blueprint"], ["build", "Running"], ["review", "In review"], ["stop", "Stopped"], ["ship", "Merged"]];
const WORDS: Record<string, string> = { idea: "not in line yet", ship: "finished", build: "in progress", plan: "being blueprinted", queue: "waiting its turn", review: "being reviewed", stop: "paused" };
const isWord = (w: string): boolean => /^[\p{L}\p{N}][\p{L}\p{N} _:.-]{0,39}$/u.test(w);
/** A plugin's phase's name, without tehas's prefix, when it is a short word. */
const phaseName = (kind: string | undefined): string | null => (kind && kind.startsWith("tehas:p-") && isWord(kind.slice(8)) ? kind.slice(8) : null);
/** A stage Obeya does not know, by its word as it came, or null: unreadable. */
const otherWord = (t: TicketRow): string | null => (t.stage || typeof t.kind !== "string" ? null : phaseName(t.kind) || (isWord(t.kind) ? t.kind : null));
/** The group a ticket is listed in: its stage, or "other". */
export const stageKey = (t: { stage: string | null }): string => (STAGES.some(([k]) => k === t.stage) ? (t.stage as string) : "other");
/** A stage's name. */
export const stageName = (k: string): string => (k === "other" ? "Other" : (STAGES.find(([x]) => x === k) ?? ["", k])[1]);
/** A ticket's stage as a list names it: an unknown one by its word. */
export const stageNameOf = (t: TicketRow): string => (stageKey(t) !== "other" ? stageName(stageKey(t)) : otherWord(t) || "Unreadable");
/** How a ticket stands, in a few words. */
export function words(t: TicketRow): string {
  if (t.kind === "not_ready") return "waiting for your go-ahead";
  if (t.kind === "question") return "waiting on you";
  const w = otherWord(t);
  return (t.stage && WORDS[t.stage]) || (w ? "at " + w : "open");
}
/** A ticket by number, as last read. */
export const ticketOf = (n: number | null | undefined): TicketRow | undefined => world.list.find((t) => t.n === n);
/** A release's title by its word, as the board names it. */
export const releaseTitle = (w: string | null | undefined): string => world.slots.find((x) => x.slot === w)?.title || w || "No release";
/** A ticket's release as a list says it: unreadable ones are never in none. */
export const relCell = (t: { release?: string | null }): string => (world.placesUnread ? "Unreadable" : releaseTitle(t.release));

// ---- Small drawings the parts share ----

/** Placeholders while a read is out (the prototype's skeleton). */
export function skeleton(rows: number, cls?: string): Element {
  return html`<div class=${"obeya-skel-wrap" + (cls ? " " + cls : "")} aria-busy="true" aria-label="Loading">${Array.from({ length: rows }, () => html`<div class="obeya-skel"></div>`)}</div>`;
}

/** A node that answers a press with `fn`, by the browser's own listener. */
export function onPress<T extends Element>(el: T, fn: (e: Event) => void): T {
  el.addEventListener("click", fn);
  return el;
}

/** A press inside a row: a span that acts as a button by click and by key. */
export function inner(cls: string, label: string, fn: () => void, body: unknown, title: string, pressed?: boolean): Element {
  const el = html`<span class=${cls} role="button" tabindex="0" title=${title} aria-label=${label}>${body}</span>` as Element;
  if (pressed !== undefined) el.setAttribute("aria-pressed", String(pressed));
  el.addEventListener("click", (e: Event) => {
    e.stopPropagation();
    fn();
  });
  el.addEventListener("keydown", (e: Event) => {
    const k = (e as KeyboardEvent).key;
    if (k === "Enter" || k === " ") {
      e.preventDefault();
      e.stopPropagation();
      fn();
    }
  });
  return el;
}

/** The pin's drawing (the prototype's PIN). */
export const pinIcon = (): Element =>
  html`<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M6 2h4l-.6 4.2L12 8.5v1H8.6V14L8 14.6 7.4 14V9.5H4v-1l2.6-2.3z" fill="currentColor"/></svg>`;

/** An epic's number, wearing its stack. */
export function epicId(n: number, cls = "obeya-id"): Element {
  return html`<span class=${cls + " obeya-epic-id"} title=${"Epic #" + n + ", a group of tickets"}><svg viewBox="0 0 16 16" aria-hidden="true"><path d="M8 2 14 5 8 8 2 5z" fill="currentColor"/><path d="M2.5 8 8 11l5.5-3M2.5 11 8 14l5.5-3" stroke="currentColor" stroke-width="1.4" fill="none" stroke-linecap="round" stroke-linejoin="round"/></svg>#${n}</span>`;
}

/** A chat's number, an epic's with its stack, or its chip. */
export function chatId(c: Chat): Element {
  const n = isWizard(c) ? c.filed : c.ticket;
  if (!n) return html`<span class="obeya-id obeya-chip">${c.draft === "open" || c.draft === "kept" ? "Draft" : "New"}</span>`;
  return c.kind === "epic" || c.joined ? epicId(n) : html`<span class="obeya-id">#${n}</span>`;
}

/** The address of a route, written as a step of history. */
export function go(d: Document, r: Partial<Route>, mode: "push" | "replace" = "push"): void {
  const w = d.defaultView;
  if (!w) return;
  const full: Route = { chat: null, view: null, plan: false, list: null, q: "", m: null, ...r };
  writeRoute(w.history, w.location, full, mode, baseOf(d));
}

/** The route on screen now. */
export function here(d: Document): Route | null {
  const w = d.defaultView;
  return w ? routeFromLocation(w.location, baseOf(d)) : null;
}

/** Pins a chat or takes its pin away; the server's pins are the truth. */
export async function togglePin(ctx: ViewCtx, c: Chat): Promise<void> {
  const on = !c.pinned;
  if (on && world.pins.length >= PINS_MAX) {
    ctx.toast("You can pin up to " + PINS_MAX + " chats. Unpin one first, then try again.");
    return;
  }
  const a = await ctx.source.request("POST", "/chats/" + encodeURIComponent(c.cid) + "/pin", JSON.stringify({ on }));
  const b = a.body as { pins?: unknown } | null;
  if (!a.ok) {
    ctx.toast(said(a, DOWN));
    return;
  }
  if (b && Array.isArray(b.pins)) world.pins = b.pins.filter((x): x is string => typeof x === "string");
  else world.pins = on ? world.pins.concat(c.cid) : world.pins.filter((x) => x !== c.cid);
  for (const k of world.chats) k.pinned = world.pins.includes(k.cid);
  bump();
}

/** Asks before a chat is removed; once removed, it leaves the side. */
async function askRemove(ctx: ViewCtx, c: Chat): Promise<void> {
  const yes = await ctx.confirm({ title: "Remove this chat?", what: chatTitle(c), yes: "Remove", danger: true });
  if (!yes) return;
  const a = await ctx.source.request("DELETE", "/chats/" + encodeURIComponent(c.cid), JSON.stringify({ log: false, answers_ask: false }));
  if (!a.ok) {
    ctx.toast(doneOf(a, said(a, DOWN)), staysOf(a));
    return;
  }
  // A chat that is gone from the list says so itself: only more is told.
  const more = doneOf(a, "");
  if (more) ctx.toast(more, staysOf(a));
  world.chats = world.chats.filter((x) => x.cid !== c.cid);
  world.pins = world.pins.filter((x) => x !== c.cid);
  world.gone = world.gone.concat(c.cid);
  bump();
  if (world.cur.cid === c.cid) go(ctx.document, {}, "replace");
}

/** The "View all" under a column. */
export function allButton(n: number, show: () => void): Element {
  return onPress(html`<button class="obeya-all" type="button">View all ${n}</button>` as Element, (e) => {
    e.stopPropagation();
    show();
  });
}

/** Opens a list by writing its address; the list follows the address. */
export function openList(d: Document, l: NonNullable<Route["list"]>, q = ""): void {
  const r = here(d);
  go(d, { ...(r ?? {}), list: l, q: q || (r ? r.q : "") }, "push");
}

// ---- The side's rows ----

/**
 * One thing that needs the person, as the side says it. A row of a chat
 * opens it: the press writes the address of the chat it names, as the
 * prototype's rows do, and the chat itself is U6's to draw.
 * @param {NeedRow} x @param {(r: Route) => void} open
 */
function row(x: NeedRow, open: (r: Route) => void): Element {
  const press = (): void => {
    if (x.n !== undefined) open({ chat: { n: x.n }, view: null, plan: false, list: null, q: "", m: null });
    else if (x.cid !== undefined) open({ chat: { cid: x.cid }, view: null, plan: false, list: null, q: "", m: null });
  };
  if (x.kind === "left") {
    const sub = x.cid === undefined ? undefined : world.chats.find((c) => c.cid === x.cid);
    const el = html`<button type="button" class="obeya-row obeya-remind obeya-k-left obeya-nudge"><svg class="obeya-bell" viewBox="0 0 20 20" aria-hidden="true"><path d="M5 14V9a5 5 0 0 1 10 0v5l1.5 1.5h-13zM8.5 17.5h3" stroke="currentColor" stroke-width="1.8" fill="none" stroke-linejoin="round" stroke-linecap="round"/></svg><span class="obeya-t">${x.text}${sub ? html`<span class="obeya-sub">${chatTitle(sub)}</span>` : null}</span></button>`;
    el.addEventListener("click", press);
    return el;
  }
  const el = html`<button type="button" class=${"obeya-row obeya-k-" + x.kind + " obeya-listed"} aria-current=${String(x.n !== undefined && world.cur.n === x.n)} title=${x.text}>${x.n === undefined ? null : html`<span class="obeya-id">#${x.n}</span>`}<span class="obeya-t">${x.text}</span></button>`;
  el.addEventListener("click", press);
  return el;
}

/** One chat's row in the side: it opens the chat; its pin and remove act in place. */
function chatRow(ctx: ViewCtx, c: Chat, now: number): Element {
  const [, cls] = chatKind(c);
  const own = !!(c.title || !isWizard(c));
  const r = html`<button type="button" class=${"obeya-row obeya-listed " + cls + (c.unread ? " obeya-unread" : "")} aria-current=${String(c.cid === world.cur.cid)}
    title=${c.busy ? "Working on it" : c.unread ? "New: " + c.unread : chatState(c)}>${chatId(c)}<span class="obeya-t">${c.title || "New chat"}</span>${c.busy
    ? html`<span class="obeya-spin"></span>`
    : html`<span class="obeya-m">${short(c.at, now)}</span>`}${own
    ? [
        inner("obeya-pin" + (c.pinned ? " obeya-on" : ""), (c.pinned ? "Unpin " : "Pin ") + chatTitle(c), () => void togglePin(ctx, c), pinIcon(), c.pinned ? "Unpin from the top" : "Pin to the top", !!c.pinned),
        inner("obeya-x", "Remove " + chatTitle(c), () => void askRemove(ctx, c), "×", "Remove this chat"),
      ]
    : null}</button>` as Element;
  r.addEventListener("click", () => go(ctx.document, { chat: { cid: c.cid } }));
  return r;
}

/** One recently opened ticket's row in the tickets pane. */
function recentRow(d: Document, n: number, at: number, now: number): Element | null {
  const t = ticketOf(n);
  if (!t) return null;
  const r = html`<button type="button" class=${"obeya-row obeya-listed obeya-s-" + stageKey(t)} aria-current=${String(world.cur.n === n)} title=${t.title + ", " + words(t) + "."}><span class="obeya-id">#${n}</span><span class="obeya-t">${t.title}</span><span class="obeya-m">${short(at, now)}</span></button>` as Element;
  r.addEventListener("click", () => go(d, { chat: { n } }));
  return r;
}

/** The chats pane: the chats as /state said them, placeholders while it is out. */
function drawChats(ctx: ViewCtx): unknown {
  worldTick();
  if (world.state === "idle" || world.state === "loading") return skeleton(4);
  if (world.state === "down") return html`<p class="obeya-empty">${DOWN}</p>`;
  if (!world.chats.length && world.notice) return html`<p class="obeya-empty obeya-told">${world.notice}</p>`;
  const now = Date.now(), cs = listed();
  return [cs.slice(0, SHOWN).map((c) => chatRow(ctx, c, now)), cs.length > SHOWN ? allButton(cs.length, () => openList(ctx.document, { kind: "chats" })) : null];
}

/** The tickets pane: the tickets the person opened lately, the latest first; placeholders while a read is out. */
function drawRecent(ctx: ViewCtx): unknown {
  worldTick();
  if (world.state === "down" || world.tickets === "down" || !world.readable) return html`<p class="obeya-empty">${DOWN}</p>`;
  if (world.state !== "ready" || world.tickets !== "ready") return skeleton(4);
  const now = Date.now(), mine = world.recent.filter((x) => ticketOf(x.n));
  if (!mine.length) return html`<p class="obeya-empty">Tickets you open show here, so you can get back to them.</p>`;
  return [
    mine.slice(0, SHOWN).map((x) => recentRow(ctx.document, x.n, x.at, now)),
    mine.length > SHOWN ? allButton(mine.length, () => openList(ctx.document, { kind: "recent" })) : null,
  ];
}

/** The two tabs over the panes: Chats and Tickets. */
function bindTabs(d: Document): void {
  const tabs = [...d.querySelectorAll<HTMLElement>(".obeya-seg button")];
  for (const b of tabs) {
    b.addEventListener("click", () => {
      for (const x of tabs) x.setAttribute("aria-selected", String(x === b));
      for (const pane of d.querySelectorAll<HTMLElement>(".obeya-pane")) {
        const off = pane.id !== b.dataset.obeyaPane;
        pane.classList.toggle("obeya-off", off);
        pane.inert = off;
        if (off) pane.setAttribute("aria-hidden", "true");
        else pane.removeAttribute("aria-hidden");
      }
    });
  }
}

/** The chat or ticket the route names, kept for the rows' aria-current. */
function follow(d: Document): void {
  const w = d.defaultView;
  if (!w) return;
  const take = (r: Route): void => {
    const c = r.chat;
    world.cur = c && c.n ? { n: c.n } : c && c.cid ? { cid: c.cid } : {};
    bump();
  };
  take(routeFromLocation(w.location, baseOf(d)));
  followRoute(w, take);
}

/** On a narrow page the side is a drawer: its button opens and shuts it, and a press beside it, Escape or a chat chosen shuts it. */
function bindDrawer(d: Document): void {
  const w = d.defaultView;
  if (!w) return;
  const isOpen = (): boolean => d.body.classList.contains("obeya-side-open");
  d.getElementById("obeya-side-toggle")?.addEventListener("click", () => showSide(!isOpen()));
  d.getElementById("obeya-side-scrim")?.addEventListener("click", () => showSide(false));
  d.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && isOpen() && !d.querySelector("dialog[open]")) showSide(false);
  });
  // The chat on screen, pressed again, writes no address: the row says it too.
  d.getElementById("obeya-side")?.addEventListener("click", (e) => {
    if ((e.target as Element).closest(".obeya-row, .obeya-newchat")) showSide(false);
  });
  followRoute(w, () => showSide(false));
}

/** The side: the needs, as the server last said them, then the chats and the tickets. */
export function mountSide(ctx: ViewCtx): void {
  const d = ctx.document;
  const a = d.getElementById("obeya-attn");
  if (!a) return;
  const w = d.defaultView;
  const open = (r: Route): void => {
    if (w) writeRoute(w.history, w.location, r, "push", baseOf(d));
  };
  const count = (): string => String(ctx.store.state.needs.length);
  // The reads of the world: only where the page has its source (a test
  // of the needs alone mounts without one).
  const live = !!ctx.source;
  if (live) {
    sideCtx = ctx;
    follow(d);
    void needState(ctx);
    void needTickets(ctx);
  }
  createRoot(() => {
    insert(a, () => {
      const s = ctx.store.state;
      if (live) worldTick();
      if (s.needs.length === 0) {
        return s.phase === "loading"
          ? html`<div class="obeya-skel-wrap">${Array.from({ length: 3 }, () => html`<div class="obeya-skel"></div>`)}</div>`
          : html`<p class="obeya-empty">${NOTHING_NEEDS}</p>`;
      }
      return [
        s.needs.slice(0, SHOWN).map((x) => row(x, open)),
        live && s.needs.length > SHOWN ? allButton(s.needs.length, () => openList(d, { kind: "needs" })) : null,
      ];
    });
    const n = d.getElementById("obeya-attn-n");
    if (n) {
      insert(n, () => count());
      createEffect(
        () => ctx.store.state.needs.length,
        () => {
          n.dataset.obeyaN = count();
        },
      );
    }
    // Where the side is a drawer, its button says it instead.
    const onButton = d.getElementById("obeya-side-n");
    if (onButton) {
      createEffect(
        () => ctx.store.state.needs.length,
        (len: number) => {
          onButton.hidden = !len;
          onButton.textContent = String(len);
        },
      );
    }
    const card = d.getElementById("obeya-needs");
    if (card) {
      createEffect(
        () => ctx.store.state.needs.length,
        (len: number) => {
          card.classList.toggle("obeya-clear", len === 0);
        },
      );
    }
    if (!live) return;
    const chats = d.getElementById("obeya-chats");
    if (chats) insert(chats, () => drawChats(ctx));
    const recent = d.getElementById("obeya-epics");
    if (recent) insert(recent, () => drawRecent(ctx));
  });
  if (live) {
    bindTabs(d);
    bindDrawer(d);
  }
}
