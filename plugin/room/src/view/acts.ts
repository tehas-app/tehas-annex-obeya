// The actions row (U5): the presses of what a chat is about, under the
// message box (#obeya-presses) and in the ticket view's pin, in one order:
// Prioritize and the safe, common presses first (Hold, Move to the front),
// the release, the preview and the pull request, then the decisive ones,
// Close last of all (D15). A row kept to one line puts what does not fit
// into More actions. Hold asks why in the page's question; an epic has its
// own presses (its release, Prioritize, Move to the front, Ask for a
// blueprint, Close epic). Every press shows it is busy while it is on its
// way, and a refusal says why in industry's words.
//
// What is offered is what the annex says: industry's presses from the
// ticket's view (GET /t/n/view), its place from the tickets and the
// releases. Nothing is guessed: a view that cannot be read offers no
// press. The presses are native elements with native listeners: the
// vendored Solid delegates a template's click only for a tree it renders
// whole (as side.ts does), and the row is drawn anew as its
// answers land. Its state (what is busy, the last answers) is this file's
// own, beside the page store.
import type { Answer, NeedRow, Route, StateBody, ViewCtx } from "./types.js";
import { createEffect, createRoot, createSignal } from "./solid.js";
import { baseOf, followRoute, routeFromLocation, writeRoute } from "./route.js";
import { DOWN, PLACES_UNREAD, minor } from "./text.js";
import { askClose, closeReasons } from "./close.js";
import { onSubmit } from "./forms.js";

// ---- What the annex says ----

/** One of industry's presses, as its view lists it. */
export interface ViewAction {
  kind: string;
  text?: string;
  enabled?: boolean;
  why?: string | null;
  reasons?: unknown;
  [k: string]: unknown;
}

/** The part of industry's view of a ticket the presses read. */
export interface ActView {
  issue?: number;
  actions?: ViewAction[];
  stage?: string;
  frozen?: boolean;
  tryIt?: { url: string; host?: string } | null;
  changes_unread?: boolean;
  progress?: { detail?: { rows?: { kind?: string; href?: string }[][] } | null } | null;
}

/** A ticket's row, as /tickets says it. */
export interface ActRow {
  n: number;
  title: string;
  stage?: string;
  isEpic?: boolean;
  epic?: number | null;
  parts?: number[];
  release?: string | null;
  hold?: unknown;
  tryIt?: { url: string } | null;
}

/** One release, as /releases says it. */
export interface ActSlot {
  slot: string;
  title?: string | null;
  units?: { pin?: { issue?: number; epic?: number } }[];
}

/**
 * What a row is drawn from. `tickets` or `slots` null: they could not be
 * read. `view` null with `unread` set: the view could not be read, and
 * `unread` says so; with no `unread`, the annex has no open ticket there.
 */
export interface ActWorld {
  n: number;
  view: ActView | null;
  tickets: ActRow[] | null;
  slots: ActSlot[] | null;
  unread?: string | null;
}

/** A press as the row draws it, in its place. */
export type Press =
  | { t: "prio"; n: number; epic: boolean }
  | { t: "act"; n: number; act: ViewAction; label: string; primary: boolean; on: boolean; why: string | null }
  | { t: "hold"; n: number; on: boolean; why: string | null }
  | { t: "rel"; n: number; epic: boolean; slot: string; choices: { slot: string; label: string }[] }
  | { t: "ships"; epic: number; in: string }
  | { t: "preview"; n: number; url: string }
  | { t: "pr"; href: string }
  | { t: "plan"; n: number; parts: number[]; left: string; why: string | null }
  | { t: "front"; n: number; slot: string }
  | { t: "close"; n: number; epic: boolean; on: boolean; why: string | null; reasons: string[] }
  | { t: "unread"; said: string };

// ---- The order (pure) ----

/** The order presses take, by industry's kind: the safe and common first. */
export const FIRST = ["hold", "plan", "top"];
const LAST = ["release", "start", "retry"];
const END = ["close"];
/** Kinds that ask for words of their own in a dialog another part draws (U7b). */
const ELSEWHERE = ["reply", "answer"];
/** Kinds an industry may still list and the room draws no more (D53). */
const GONE = ["refine"];
/** Industry's presses of `kinds`, in that order. */
export const ofKinds = <T extends { kind: string }>(xs: T[], kinds: string[]): T[] => kinds.flatMap((k) => xs.filter((a) => a.kind === k));
/** Industry's presses not among the first, the decisive ones last, and Close last of all (D15). */
export const rest = <T extends { kind: string }>(xs: T[]): T[] =>
  ofKinds(xs, LAST).concat(
    xs.filter((a) => ![...FIRST, ...LAST, ...END, ...ELSEWHERE].includes(a.kind)),
    ofKinds(xs, END),
  );
/** The kinds whose press is the one to make. */
const PRIMARY = ["retry", "approve", "start"];

const shipped = (stage: string | undefined): boolean => stage === "ship";

/**
 * A web address of industry's, or null: only an absolute http or https
 * address becomes a link or opens a window, as the page's text links
 * only those. A script's, a file's or a relative address is no link.
 */
export function webAddress(u: unknown): string | null {
  if (typeof u !== "string" || !/^https?:\/\//i.test(u)) return null;
  try {
    const p = new URL(u).protocol;
    return p === "http:" || p === "https:" ? u : null;
  } catch {
    return null;
  }
}

/** A ticket's number as the routes take it, or null. */
export const ticketNumber = (x: unknown): number | null => (typeof x === "number" && Number.isInteger(x) && x > 0 && x <= 999999999 ? x : null);

/** The releases a ticket or an epic can be moved to; an epic never into current unless it is there. */
export function releaseChoices(slots: ActSlot[], epicIn: string | null = null): { slot: string; label: string }[] {
  return slots
    .filter((x) => x.title)
    .filter((x) => epicIn === null || x.slot !== "current" || epicIn === "current")
    .map((x) => ({ slot: x.slot, label: minor(x.title) + " (" + x.slot + ")" }));
}

/** "Ships with epic #421 in 0.9", the line of a ticket in an epic. */
export const shipsWith = (epic: number, inMinor: string): string => "Ships with epic #" + epic + " in " + inMinor;

/**
 * Which epic a ticket ships with and in which release, or null: none, or
 * its release cannot be read (never its slot's name in a release's place).
 */
export function shipsOf(row: ActRow | undefined, slots: ActSlot[] | null): { epic: number; in: string } | null {
  if (!row || !row.epic || !row.release || shipped(row.stage)) return null;
  const title = (slots || []).find((x) => x.slot === row.release)?.title;
  return title ? { epic: row.epic, in: minor(title) } : null;
}

/**
 * An epic's Ask for a blueprint (D9): its tickets not started, in the
 * epic's order, and why the others are left out. Not started is in line,
 * not held and not finished. One that cannot be read is left out and said so.
 */
export function planOf(epic: ActRow, ticketOf: (n: number) => ActRow | undefined): { parts: number[]; left: string; why: string | null } {
  const c = { further: 0, finished: 0, held: 0, unread: 0 };
  const parts: number[] = [];
  const all = Array.isArray(epic.parts) ? epic.parts : [];
  for (const k of all) {
    // Only a ticket's number goes into a press's address.
    const t = ticketNumber(k) === null ? undefined : ticketOf(k);
    if (!t || !t.stage) c.unread++;
    else if (shipped(t.stage)) c.finished++;
    else if (t.stage !== "queue") c.further++;
    else if (t.hold) c.held++;
    else parts.push(k);
  }
  const be = (k: number, what: string): string[] => (k ? [k + (k === 1 ? " is " : " are ") + what] : []);
  const bits = [...be(c.further, "already further along"), ...be(c.finished, "finished"), ...be(c.held, "on hold"), ...be(c.unread, "not readable now")];
  const left = bits.length < 2 ? bits.join("") : bits.slice(0, -1).join(", ") + " and " + bits[bits.length - 1];
  const why = parts.length ? null : !all.length ? "Epic #" + epic.n + " has no tickets yet." : "No ticket of epic #" + epic.n + " waits for a blueprint" + (left ? ": " + left : "") + ".";
  return { parts, left, why };
}

/** Once sent: how many were asked, why the others were left out, and each industry refused, in its words. */
export function planSaid(n: number, asked: number, left: string, refused: { n: number; why: string }[]): string {
  return [
    asked ? "Asked for a blueprint for " + asked + (asked === 1 ? " ticket" : " tickets") + " of epic #" + n + "." : "No blueprint was asked for on epic #" + n + ".",
    left ? left + "." : "",
    ...refused.map((r) => "#" + r.n + " was refused: " + r.why),
  ]
    .filter(Boolean)
    .join(" ");
}

/** The Close press of a view's actions, or null when industry lists none that reads. */
function closePress(n: number, epic: boolean, acts: ViewAction[]): Press | null {
  const a = acts.find((x) => x.kind === "close");
  const reasons = a ? closeReasons(a) : null;
  if (!a || !reasons) return null;
  return { t: "close", n, epic, on: a.enabled !== false, why: a.why ?? null, reasons };
}

/** An offered press as the row draws it. */
function offered(n: number, a: ViewAction): Press {
  if (a.kind === "hold") return { t: "hold", n, on: a.enabled !== false, why: a.why ?? null };
  return { t: "act", n, act: a, label: a.text || a.kind, primary: PRIMARY.includes(a.kind), on: a.enabled !== false, why: a.why ?? null };
}

/**
 * The presses of ticket or epic `w.n`, in the row's order. `inSheet` is
 * the ticket view's: a ticket in an epic says there which release it
 * ships with, in the release's place. None for a closed ticket. What
 * cannot be read is said in its place and offers no press: a view or the
 * tickets unread, the whole row; the releases unread, the release.
 */
export function pressesOf(w: ActWorld, inSheet: boolean): Press[] {
  if (!w.tickets) return [{ t: "unread", said: DOWN }];
  const row = w.tickets.find((t) => t.n === w.n);
  if (row && row.isEpic) return epicPresses(w, row);
  const v = w.view;
  if (!v) return w.unread ? [{ t: "unread", said: w.unread }] : [];
  // A stage neither the view nor the tickets give is not known: nothing
  // that hangs on it is offered.
  const stage = v.stage || row?.stage || null;
  const acts = (Array.isArray(v.actions) ? v.actions : []).filter((a) => a && typeof a.kind === "string" && !GONE.includes(a.kind));
  const out: Press[] = [];
  const open = stage !== null && !shipped(stage);
  if (row && row.release && open) out.push({ t: "prio", n: w.n, epic: false });
  for (const a of ofKinds(acts, FIRST)) out.push(offered(w.n, a));
  if (row && row.release && open) {
    const choices = releaseChoices(w.slots || []);
    const ships = shipsOf(row, w.slots);
    if (row.epic) {
      if (inSheet) out.push(ships ? { t: "ships", epic: ships.epic, in: ships.in } : { t: "unread", said: PLACES_UNREAD });
    } else if (choices.some((c) => c.slot === row.release)) out.push({ t: "rel", n: w.n, epic: false, slot: row.release, choices });
    else out.push({ t: "unread", said: PLACES_UNREAD });
  }
  const tryUrl = webAddress(v.tryIt?.url) ?? webAddress(row?.tryIt?.url);
  if (open && tryUrl) out.push({ t: "preview", n: w.n, url: tryUrl });
  const lines = v.progress?.detail?.rows;
  const link = (Array.isArray(lines) ? lines.flatMap((x) => (Array.isArray(x) ? x : [])) : []).find((p) => p && typeof p === "object" && p.kind === "link" && p.href);
  const href = webAddress(link?.href);
  if (stage === "review" && !v.changes_unread && href) out.push({ t: "pr", href });
  for (const a of rest(acts)) {
    if (a.kind === "close") {
      const c = closePress(w.n, false, acts);
      if (c) out.push(c);
    } else out.push(offered(w.n, a));
  }
  return out;
}

/** An epic's own presses: Prioritize, Ask for a blueprint, the front of its release, its release, Close epic. */
function epicPresses(w: ActWorld, epic: ActRow): Press[] {
  if (!w.slots) return [{ t: "unread", said: PLACES_UNREAD }];
  const col = w.slots.find((x) => (x.units || []).some((u) => u.pin?.epic === epic.n));
  if (!col) return [];
  const at = (col.units || []).findIndex((u) => u.pin?.epic === epic.n);
  const plan = planOf(epic, (k) => (w.tickets || []).find((t) => t.n === k));
  const out: Press[] = [{ t: "prio", n: epic.n, epic: true }, { t: "plan", n: epic.n, parts: plan.parts, left: plan.left, why: plan.why }];
  if (at > 0) out.push({ t: "front", n: epic.n, slot: col.slot });
  out.push({ t: "rel", n: epic.n, epic: true, slot: col.slot, choices: releaseChoices(w.slots, col.slot) });
  const c = w.view && Array.isArray(w.view.actions) ? closePress(epic.n, true, w.view.actions) : null;
  if (c) out.push(c);
  return out;
}

// ---- Fit to one line ----

const PRIO_SVG =
  '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M5 13V3M5 3 2.5 5.5M5 3l2.5 2.5M11 3v10M11 13l-2.5-2.5M11 13l2.5-2.5" stroke="currentColor" stroke-width="1.5" fill="none" stroke-linecap="round" stroke-linejoin="round"/></svg>';
const STACK_SVG =
  '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M8 2 14 5 8 8 2 5z" fill="currentColor"/><path d="M2.5 8 8 11l5.5-3M2.5 11 8 14l5.5-3" stroke="currentColor" stroke-width="1.4" fill="none" stroke-linecap="round" stroke-linejoin="round"/></svg>';

/** An element of the page's own. */
function el<K extends keyof HTMLElementTagNameMap>(d: Document, tag: K, cls?: string | null, text?: string): HTMLElementTagNameMap[K] {
  const e = d.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
}

let moreSeq = 0;
/**
 * A row's fitter, kept on the row itself under a key the whole realm
 * shares, not in this module: a second copy of this module (the oracle
 * can load a page's code twice onto one document) then finds the fitter
 * the first set up. Two fitters on one row each put their More actions
 * last, answer each other's writes, and never stop.
 */
const FIT = Symbol.for("tehas.room.fitRow");
type Fitted = HTMLElement & { [FIT]?: () => void };
const fitters = {
  get: (line: HTMLElement): (() => void) | undefined => (line as Fitted)[FIT],
  set: (line: HTMLElement, fit: () => void): void => {
    (line as Fitted)[FIT] = fit;
  },
  delete: (line: HTMLElement): void => {
    delete (line as Fitted)[FIT];
  },
};

/**
 * Keeps a row of presses to one line: the safe and common ones stay
 * first, and those that do not fit move, as stand-ins that press the real
 * ones, into More actions at the row's end. Safe to call again: a row is
 * set up once, and a later call fits it anew.
 */
export function fitRow(line: HTMLElement, tries = 600): void {
  const known = fitters.get(line);
  if (known) return known();
  const d = line.ownerDocument;
  const w = d.defaultView;
  if (!w) return;
  if (!line.isConnected) {
    if (tries) w.setTimeout(() => fitRow(line, tries - 1), 16);
    return;
  }
  const wrap = el(d, "span", "obeya-more");
  const more = el(d, "button", "obeya-btn obeya-more-btn", "More actions");
  const menu = el(d, "div", "obeya-more-menu");
  more.type = "button";
  // A plain group of presses, not role=menu: the release's stand-in is a
  // select, and Tab moves between the items as anywhere else.
  menu.id = "obeya-more-" + ++moreSeq;
  menu.setAttribute("role", "group");
  menu.setAttribute("aria-label", "More actions");
  more.setAttribute("aria-controls", menu.id);
  more.setAttribute("aria-expanded", "false");
  const pop = typeof (menu as { showPopover?: unknown }).showPopover === "function";
  if (pop) {
    menu.setAttribute("popover", "");
    menu.addEventListener("toggle", (e) => more.setAttribute("aria-expanded", String((e as Event & { newState?: string }).newState === "open")));
  } else menu.hidden = true;
  wrap.append(more, menu);
  const shut = (): void => {
    if (pop) menu.hidePopover();
    else {
      menu.hidden = true;
      more.setAttribute("aria-expanded", "false");
    }
  };
  const place = (): void => {
    const r = more.getBoundingClientRect();
    const up = r.bottom + menu.offsetHeight + 8 > w.innerHeight;
    menu.style.left = Math.max(8, Math.min(r.right - menu.offsetWidth, w.innerWidth - menu.offsetWidth - 8)) + "px";
    menu.style.top = (up ? r.top - menu.offsetHeight - 6 : r.bottom + 6) + "px";
  };
  more.addEventListener("click", () => {
    if (pop) {
      menu.togglePopover();
      if (menu.matches(":popover-open")) place();
    } else {
      menu.hidden = !menu.hidden;
      more.setAttribute("aria-expanded", String(!menu.hidden));
    }
  });
  /** A stand-in for a press that did not fit. */
  const standIn = (k: HTMLElement): HTMLElement => {
    const sel = k.querySelector("select");
    if (sel) {
      const l = el(d, "label", "obeya-more-rel");
      const s2 = sel.cloneNode(true) as HTMLSelectElement;
      s2.value = sel.value;
      s2.addEventListener("change", () => {
        sel.value = s2.value;
        sel.dispatchEvent(new w.Event("change", { bubbles: true }));
        shut();
      });
      l.append(((k.firstChild && k.firstChild.textContent) || "Release").trim() + " ", s2);
      return l;
    }
    const b = el(d, "button", "obeya-more-item", (k.textContent || "").trim());
    b.type = "button";
    // Words in the row, not a press, stand in as words: off, never a press that does nothing.
    const press = k.tagName === "BUTTON" || k.tagName === "A";
    b.disabled = !press || !!(k as HTMLButtonElement).disabled;
    if (k.getAttribute("aria-busy") === "true") b.setAttribute("aria-busy", "true");
    if (k.title) b.title = k.title;
    b.addEventListener("click", () => {
      shut();
      k.click();
    });
    return b;
  };
  const watch = new w.MutationObserver(() => fit());
  const on = (): void => watch.observe(line, { childList: true, subtree: true, attributes: true, attributeFilter: ["disabled", "aria-busy", "hidden"] });
  let ro: ResizeObserver | null = null;
  function fit(): void {
    watch.disconnect();
    // The row left the page: let go of it, and of its watchers.
    if (!line.isConnected) {
      if (ro) ro.disconnect();
      wrap.remove();
      fitters.delete(line);
      return;
    }
    const items = [...line.children].filter((k): k is HTMLElement => k !== wrap);
    for (const k of items) k.classList.remove("obeya-over");
    if (wrap.parentNode !== line || line.lastElementChild !== wrap) line.append(wrap);
    wrap.hidden = false;
    // On a second line: its top below the first line's middle. Read afresh
    // each time: the row moves as it loses a line.
    const first = items[0];
    const over = (k: HTMLElement): boolean => !!first && k.offsetTop > first.offsetTop + first.offsetHeight / 2;
    let i = items.length;
    if (items.some(over) || (items.length && over(wrap))) {
      while (i > 1 && (items.slice(0, i).some(over) || over(wrap))) items[--i]?.classList.add("obeya-over");
    }
    const out = items.slice(i);
    wrap.hidden = !out.length;
    menu.replaceChildren(...out.map(standIn));
    // A press pressed from the menu is busy out of sight: More actions shows it.
    if (out.some((k) => k.getAttribute("aria-busy") === "true")) more.setAttribute("aria-busy", "true");
    else more.removeAttribute("aria-busy");
    if (!out.length) shut();
    watch.takeRecords();
    on();
  }
  fitters.set(line, fit);
  if (typeof w.ResizeObserver === "function") (ro = new w.ResizeObserver(() => fit())).observe(line);
  if (d.fonts && typeof d.fonts.addEventListener === "function") {
    void d.fonts.ready.then(() => fit());
    d.fonts.addEventListener("loadingdone", () => fit());
  }
  fit();
}

// ---- The page's side of a press ----

/** What was pressed, busy until it is answered: "act:455:hold", "move:455", "plan:415", "front:421". */
const busy = new Set<string>();
const heard = new Set<(n: number) => void>();

/**
 * Hears every write a press here made, with the ticket it was on: the
 * logbook, the chat and the board read again on it (a seam for U1, U3, U4
 * and U6 until the store carries a write of its own).
 */
export function onActed(fn: (n: number) => void): () => void {
  heard.add(fn);
  return () => heard.delete(fn);
}

/** The words of an answer that refused, or the page's own when none came. */
export function saidOf(a: Answer): string {
  const b = a.body as { said?: unknown; error?: unknown } | null;
  if (a.status === 0 || !b) return DOWN;
  return typeof b.said === "string" ? b.said : typeof b.error === "string" ? b.error : DOWN;
}

/** The route on screen now. */
function routeNow(d: Document): Route | null {
  const w = d.defaultView;
  return w ? routeFromLocation(w.location, baseOf(d)) : null;
}

const sameChat = (a: Route | null, b: Route | null): boolean => JSON.stringify(a?.chat ?? null) === JSON.stringify(b?.chat ?? null);

/**
 * Closes the ticket view on the chat it is over, as its close button does:
 * the address is replaced, so back does not open it again, and the focus
 * leaves it. Only when the person is still on it (`at`, the route the
 * press was made on): one who went elsewhere stays there.
 */
export function closeTicketView(ctx: ViewCtx, at?: Route | null): void {
  const d = ctx.document;
  const w = d.defaultView;
  const r = routeNow(d);
  if (!w || !r || r.view !== "ticket") return;
  if (at && (at.view !== "ticket" || !sameChat(at, r))) return;
  writeRoute(w.history, w.location, { ...r, view: null }, "replace", baseOf(d));
  const sheet = d.getElementById("obeya-sheet");
  if (sheet && sheet.contains(d.activeElement)) (d.getElementById("obeya-box") as HTMLElement | null)?.focus();
}

/** The person's needs read again, so a ticket closed or held leaves Needs you. */
async function needsAgain(ctx: ViewCtx): Promise<void> {
  const s = await ctx.source.get("/state");
  if (s.ok && s.body && typeof s.body === "object") {
    const needs = (s.body as StateBody).needs;
    if (Array.isArray(needs)) ctx.store.actions.patch({ needs: needs as NeedRow[] });
  }
}

/** Every part that hears writes hears this one: one that fails stops none of the others. */
function tell(n: number): void {
  for (const fn of heard) {
    try {
      fn(n);
    } catch (e) {
      console.error(e);
    }
  }
}

// ---- The other parts' seams, found by name ----

/** The seams of other parts this row calls, each found by its name in its part's file (no import of the part). */
export type SeamName = "pinActions" | "ticketChanged" | "reloadChat";
/** Finds a seam by name: the function, or null when it is not there. */
export type FindSeam = (name: SeamName) => Promise<((...args: never[]) => unknown) | null>;

/** What the page says, once for each, of a seam that is not there. */
export const seamAbsent = (name: SeamName): string => "the actions row's seam " + name + " is not there";

/**
 * A finder over the parts' files: each seam looked up once, by name, in
 * what its loader gives. One that is not there, or whose part would not
 * load, is said once by name, never silently left out.
 * @param {Record<SeamName, () => Promise<unknown>>} loads
 */
export function seamFinder(loads: Record<SeamName, () => Promise<unknown>>): FindSeam {
  const found = new Map<SeamName, Promise<((...args: never[]) => unknown) | null>>();
  return (name) => {
    let f = found.get(name);
    if (!f) {
      f = (async () => {
        try {
          const fn = ((await loads[name]()) as Record<string, unknown> | null)?.[name];
          if (typeof fn === "function") return fn as (...args: never[]) => unknown;
        } catch (e) {
          console.error(seamAbsent(name), e);
          return null;
        }
        console.error(seamAbsent(name));
        return null;
      })();
      found.set(name, f);
    }
    return f;
  };
}

/** The page's own: the ticket view's pin (U4), the ticket on screen (U4), the chat (U6). */
const pageSeams = seamFinder({
  pinActions: () => import("./ticket.js"),
  ticketChanged: () => import("./topic.js"),
  reloadChat: () => import("./chat.js"),
});

/**
 * After a write, the ticket on screen and the chat are read again through
 * their parts' seams, so the head, the logbook, the ticket view and the
 * chat's note say what the write made. One that fails stops none of the
 * others.
 */
async function readAgain(ctx: ViewCtx): Promise<void> {
  const find = room(ctx).find;
  const call = async (name: SeamName, ...args: unknown[]): Promise<void> => {
    try {
      const fn = (await find(name)) as ((...a: unknown[]) => unknown) | null;
      if (fn) await fn(...args);
    } catch (e) {
      console.error(e);
    }
  };
  await Promise.all([call("ticketChanged", ctx.document), call("reloadChat")]);
}

/** After a write: every row reads again, the needs too, the ticket and the chat on screen, and the other parts hear it. */
async function wrote(ctx: ViewCtx, n: number): Promise<void> {
  tell(n);
  await Promise.all([refreshActs(ctx), needsAgain(ctx), readAgain(ctx)]);
}

/** Shows `b` busy and off at once, until `go` ends. */
async function pressing(ctx: ViewCtx, b: HTMLElement, key: string, go: () => Promise<void>): Promise<void> {
  if (busy.has(key)) return;
  busy.add(key);
  setBusy(b, true);
  try {
    await go();
  } finally {
    busy.delete(key);
    if (b.isConnected) setBusy(b, false);
    drawAll(ctx);
  }
}

function setBusy(b: HTMLElement, on: boolean): void {
  (b as HTMLButtonElement).disabled = on;
  if (on) b.setAttribute("aria-busy", "true");
  else b.removeAttribute("aria-busy");
}


/**
 * One of industry's presses on ticket `n`, as its view offers it. Once
 * made the ticket view closes, and a press on a ticket the chat is not
 * about opens that ticket's chat; a filed draft's presses are on the one
 * it filed, so the person stays in the draft.
 */
async function act(ctx: ViewCtx, n: number, body: Record<string, unknown>): Promise<boolean> {
  const at = routeNow(ctx.document);
  const a = await ctx.source.request("POST", "/t/" + n + "/act", JSON.stringify(body));
  if (!a.ok) {
    ctx.toast(saidOf(a));
    await refreshActs(ctx);
    return false;
  }
  closeTicketView(ctx, at);
  const d = ctx.document;
  const w = d.defaultView;
  if (w && room(ctx).about !== n) {
    const r = routeNow(d);
    if (r) writeRoute(w.history, w.location, { ...r, chat: { n }, view: null }, "push", baseOf(d));
  }
  await wrote(ctx, n);
  return true;
}

/** A release move: under the box or in the ticket view; the view closes once it is made, if the person is still on it. */
async function move(ctx: ViewCtx, n: number, epic: boolean, to: string, place: number | null, inSheet: boolean): Promise<void> {
  const at = routeNow(ctx.document);
  const body: Record<string, unknown> = { pin: epic ? { epic: n } : { issue: n }, to };
  if (place !== null) body.at = place;
  const a = await ctx.source.request("POST", "/releases/move", JSON.stringify(body));
  if (!a.ok) {
    ctx.toast(saidOf(a));
    return;
  }
  // The rows read again while the release still shows it is busy: it is
  // free once it shows the new one.
  await loadAll(ctx);
  const said = (a.body as { said?: unknown } | null)?.said;
  if (typeof said === "string") ctx.toast(said);
  if (inSheet) closeTicketView(ctx, at);
  tell(n);
  await readAgain(ctx);
}

/** Hold asks why first: the reason goes on the ticket. */
export function askHold(ctx: ViewCtx, n: number): void {
  const d = ctx.document;
  const dlg = d.getElementById("obeya-confirm") as HTMLDialogElement | null;
  if (!dlg) return;
  const f = el(d, "form", "obeya-hold-form");
  const h = el(d, "h2", null, "Hold #" + n);
  h.id = "obeya-confirm-title";
  const why = el(d, "input", "obeya-hold-why");
  why.placeholder = "Why hold it?";
  why.required = true;
  why.maxLength = 300;
  why.setAttribute("aria-label", "Why hold #" + n);
  const ft = el(d, "div", "obeya-confirm-foot");
  const keep = el(d, "button", "obeya-btn", "Keep it going");
  keep.type = "button";
  keep.addEventListener("click", () => dlg.close());
  const go = el(d, "button", "obeya-btn obeya-primary", "Hold");
  go.type = "submit";
  ft.append(keep, go);
  f.append(h, el(d, "p", null, "The factory leaves it until the hold is lifted. The reason is posted on the ticket."), why, ft);
  onSubmit(f, () => {
    const reason = why.value.trim();
    if (!reason) {
      why.reportValidity();
      return;
    }
    if (go.getAttribute("aria-busy") === "true") return;
    keep.disabled = true;
    setBusy(go, true);
    go.textContent = "Holding…";
    // The row's Hold is busy too, until industry has answered.
    const key = "act:" + n + ":hold";
    busy.add(key);
    drawAll(ctx);
    void act(ctx, n, { kind: "hold", reason }).finally(() => {
      busy.delete(key);
      drawAll(ctx);
      dlg.close();
    });
  });
  dlg.oncancel = (e) => {
    if (dlg.querySelector('button[aria-busy="true"]')) e.preventDefault();
  };
  dlg.replaceChildren(f);
  if (!dlg.open) dlg.showModal();
  why.focus();
}

/** Opens Milestones at the ticket or the epic: the board's own, or its address when the board gives no way in. */
async function prioritize(ctx: ViewCtx, n: number, epic: boolean): Promise<void> {
  const m = (await import("./board.js")) as unknown as Record<string, unknown>;
  if (typeof m.prioritize === "function") {
    (m.prioritize as (c: ViewCtx, n: number, epic?: boolean) => void)(ctx, n, epic);
    return;
  }
  const d = ctx.document;
  const w = d.defaultView;
  const r = routeNow(d);
  if (w && r) writeRoute(w.history, w.location, { ...r, view: "milestones" }, "push", baseOf(d));
}

/** Opens the preview in the page's own dialog, or in a window of its own when the page gives none. */
async function preview(ctx: ViewCtx, given: string, n: number): Promise<void> {
  const url = webAddress(given);
  if (!url) return;
  const m = (await import("./preview.js")) as unknown as Record<string, unknown>;
  if (typeof m.openPreview === "function") {
    (m.openPreview as (c: ViewCtx, url: string, n: number) => void)(ctx, url, n);
    return;
  }
  ctx.document.defaultView?.open(url, "_blank", "noopener,noreferrer");
}

/** An epic's Ask for a blueprint: one ask for each of its tickets not started, then what came of it. */
async function planEpic(ctx: ViewCtx, n: number, parts: number[], left: string): Promise<void> {
  const refused: { n: number; why: string }[] = [];
  let asked = 0;
  for (const k of parts) {
    const a = await ctx.source.request("POST", "/t/" + k + "/act", JSON.stringify({ kind: "plan" }));
    if (a.ok) asked++;
    else refused.push({ n: k, why: saidOf(a) });
  }
  ctx.toast(planSaid(n, asked, left, refused));
  await wrote(ctx, n);
}

// ---- Drawing a row ----


interface Held {
  row: HTMLElement;
  n: () => number | null;
  inSheet: boolean;
  ctx: ViewCtx;
  /** Seen in the page; read at least once. */
  seen?: boolean;
  read?: boolean;
  /** In the page when the page's watch last looked. */
  was?: boolean;
}
/** One page's rows and the answers they were last drawn from, by ticket. */
interface Room {
  rows: Set<Held>;
  worlds: Map<number, ActWorld>;
  /** As last read; null when the last read could not be read. */
  tickets: ActRow[] | null;
  slots: ActSlot[] | null;
  /** Reads are counted, and each kind of answer keeps the newest read's. */
  seq: number;
  at: { tickets: number; slots: number; views: Map<number, number> };
  /** The ticket the chat on screen is about, as its row last read it. */
  about: number | null;
  /** Whether the page is watched for a ticket view's row put in it. */
  watching?: boolean;
  /** How the other parts' seams are found. */
  find: FindSeam;
}
const rooms = new WeakMap<ViewCtx, Room>();
function room(ctx: ViewCtx): Room {
  let r = rooms.get(ctx);
  if (!r) {
    rooms.set(ctx, (r = { rows: new Set(), worlds: new Map(), tickets: [], slots: [], about: null, seq: 0, at: { tickets: 0, slots: 0, views: new Map() }, find: pageSeams }));
    // The debug output part, there now: rows drawn before it ask again.
    ctx.document.addEventListener(DEBUG_READY, () => drawAll(ctx));
  }
  return r;
}

/**
 * A ticket view's row out of the page, once it was in it or once it was
 * read: drawn and read no more while it is out. One put in the page again,
 * however late, is taken back by the page's watch (watchPage).
 */
const gone = (h: Held): boolean => h.inSheet && !h.row.isConnected && (!!h.seen || !!h.read);

/** A ticket view's row's own record, kept by the row and nowhere else, so it goes with the row. */
const heldOf = new WeakMap<HTMLElement, Held>();

/**
 * Watches the page, once for each page, for a ticket view's row put in it:
 * one let go while it was out, one read before it got there, or one that
 * was in the page before is taken back and read again, and any is drawn.
 * A row moved inside the page (in it when the watch last looked, and in it
 * again now) is only drawn again, whatever carried it; a row that was not
 * in the page then arrives, however often it was placed on its way in. No
 * timer and no limit: a row put in an hour later is drawn as one put in at
 * once.
 */
function watchPage(ctx: ViewCtx): void {
  const r = room(ctx);
  const d = ctx.document;
  const w = d.defaultView;
  if (r.watching || !w) return;
  r.watching = true;
  new w.MutationObserver((records) => {
    const found = new Set<Held>();
    const take = (e: Element): void => {
      const h = heldOf.get(e as HTMLElement);
      if (h) found.add(h);
    };
    for (const rec of records) {
      for (const node of rec.addedNodes) {
        if (node.nodeType !== 1) continue;
        take(node as Element);
        for (const k of (node as Element).querySelectorAll(".obeya-in-sheet")) take(k);
      }
    }
    for (const h of found) if (h.row.isConnected) arrived(h, !!h.was);
    // Where each row is now, for the next look.
    for (const h of [...found, ...r.rows]) h.was = h.row.isConnected;
  }).observe(d, { childList: true, subtree: true });
}

/**
 * A ticket view's row now in the page: drawn, and read again if it was let
 * go, read while it was out, or here before; one only moved (in the page
 * when the watch last looked) is not read.
 */
function arrived(h: Held, moved: boolean): void {
  const r = room(h.ctx);
  const back = !r.rows.has(h) || (!moved && (!!h.seen || !!h.read));
  r.rows.add(h);
  draw(h);
  if (back) void loadAll(h.ctx).then(() => draw(h));
}

/** Reads what every row is drawn from: the tickets, the releases, and each row's ticket view. */
async function loadAll(ctx: ViewCtx): Promise<void> {
  const r = room(ctx);
  const live = [...r.rows].filter((h) => !gone(h));
  const src = ctx.source;
  const ns = [...new Set(live.map((h) => h.n()).filter((n): n is number => n !== null))];
  const mine = ++r.seq;
  const [tk, rel, ...views] = await Promise.all([src.get("/tickets"), src.get("/releases"), ...ns.map((n) => src.get("/t/" + n + "/view"))]);
  // What cannot be read is unread, never the last answer nor none at all.
  const list = <T>(a: Answer, key: string): T[] | null => {
    const xs = a.ok && a.body && typeof a.body === "object" ? (a.body as Record<string, unknown>)[key] : null;
    return Array.isArray(xs) ? (xs as T[]) : null;
  };
  // An older read that lands after a newer one is dropped, kind by kind.
  if (mine > r.at.tickets) {
    r.at.tickets = mine;
    r.tickets = list<ActRow>(tk, "tickets");
  }
  // A factory that plans no releases says so: an empty plan, not unread.
  const none = rel.status === 404 && (rel.body as { planned?: unknown } | null)?.planned === false;
  if (mine > r.at.slots) {
    r.at.slots = mine;
    r.slots = none ? [] : list<ActSlot>(rel, "slots");
  }
  ns.forEach((n, i) => {
    if (mine <= (r.at.views.get(n) ?? 0)) return;
    r.at.views.set(n, mine);
    const v = views[i] as Answer;
    // A view whose presses are not a list does not read.
    const acts = v.ok && !!v.body && typeof v.body === "object" ? (v.body as ActView).actions : null;
    const read = v.ok && !!v.body && typeof v.body === "object" && (acts === undefined || Array.isArray(acts));
    // No open ticket there is no row; any other answer that does not read is said.
    const unread = read || v.status === 404 ? null : v.ok ? DOWN : saidOf(v);
    r.worlds.set(n, { n, view: read ? (v.body as ActView) : null, tickets: r.tickets, slots: r.slots, unread });
  });
}

/** Every row read again and drawn. */
export async function refreshActs(ctx: ViewCtx): Promise<void> {
  await loadAll(ctx);
  drawAll(ctx);
}

function drawAll(ctx: ViewCtx): void {
  const r = room(ctx);
  for (const h of [...r.rows]) {
    if (gone(h)) {
      r.rows.delete(h);
      continue;
    }
    draw(h);
  }
}

// ---- The ticket's debug output (another part's press) ----

/**
 * The document event a ticket's row asks for the debug output press with:
 * detail `{ n, press: null }`, the press in `detail.press` once it returns.
 * The part that answers checks the setting: the row puts in whatever button
 * or link of this page it is given, setting on or off, and only says the
 * press is not there when the setting is on and nothing came back. Each ask
 * wants a press of its own: one placed elsewhere (in another row) or one
 * holding a row (this one or another, placed or not) stays where it is. Anything else given (another
 * element, one of another page, one placed elsewhere) counts as nothing.
 */
export const DEBUG_ASK = "room:debug-press";
/** The document event the debug output part sends once it is there: every row draws again. */
export const DEBUG_READY = "room:debug-ready";
/** What a row says when the setting is on and no part answers with the press. */
export const DEBUG_ABSENT = "The debug output is not there.";

/** Whether the debug output setting is on, as the page store has it (read in an effect, it is followed). */
const debugOn = (ctx: ViewCtx): boolean => (ctx.store.state as { experimental?: unknown }).experimental === true;

/**
 * The ticket's "Debug output" press for the end of its row, found by name
 * at run time (no import of its part): asked for once a drawing. Never
 * silent: with the setting on and no answer, the row says it is not there.
 */
function debugPress(ctx: ViewCtx, n: number, row: HTMLElement): HTMLElement | null {
  const d = ctx.document;
  const W = d.defaultView as (Window & typeof globalThis) | null;
  if (!W) return null;
  const ask = new W.CustomEvent(DEBUG_ASK, { detail: { n, press: null as unknown } });
  d.dispatchEvent(ask);
  const press = ask.detail.press as HTMLElement | null;
  // Only a press of this page: a button or a link it owns, placed nowhere
  // but this row (never another row's), and holding no row, this one or
  // another, wherever it is placed.
  const rows = [...room(ctx).rows].map((h) => h.row);
  const holds = (p: HTMLElement): boolean => p.contains(row) || rows.some((x) => p.contains(x)) || !!p.querySelector(".obeya-t-actions, #obeya-presses");
  const mine = (p: HTMLElement): boolean => !holds(p) && (!p.parentNode || p.parentNode === row);
  if (press instanceof W.HTMLElement && press.ownerDocument === d && (press.localName === "button" || press.localName === "a") && mine(press)) return press;
  return debugOn(ctx) ? el(d, "span", "obeya-empty", DEBUG_ABSENT) : null;
}

/** One row, from the newest answer of each kind. */
function draw(h: Held): void {
  const n = h.n();
  const r = room(h.ctx);
  const v = n === null ? null : r.worlds.get(n);
  const ps = v ? pressesOf({ ...v, tickets: r.tickets, slots: r.slots }, h.inSheet) : [];
  const els = ps.map((p) => pressEl(h.ctx, p, h.inSheet));
  // A ticket's row, not an epic's, ends with its debug output, as the prototype's does.
  const epic = n !== null && (r.tickets || []).some((t) => t.n === n && t.isEpic);
  if (n !== null && v && v.view && r.tickets && !epic) {
    const db = debugPress(h.ctx, n, h.row);
    if (db) els.push(db);
  }
  h.row.replaceChildren(...els);
  // Shown once it holds a press, a release line (what cannot be read is
  // said as one, and the ships line is one), or the debug output's line
  // that it is not there: no other line counts.
  h.row.hidden = !h.row.querySelector("button:not(.obeya-more-btn), select, a, .obeya-t-rel-l, .obeya-empty");
  if (h.row.isConnected) {
    h.seen = true;
    h.row.dataset.obeyaFit = "1";
    fitRow(h.row);
  }
}

function button(d: Document, cls: string, label: string, on: boolean, why: string | null): HTMLButtonElement {
  const b = el(d, "button", cls, label);
  b.type = "button";
  if (!on) b.disabled = true;
  if (why) b.title = why;
  return b;
}

/** One press, drawn. */
function pressEl(ctx: ViewCtx, p: Press, inSheet: boolean): HTMLElement {
  const d = ctx.document;
  const mark = (b: HTMLElement, key: string): HTMLElement => {
    if (busy.has(key)) setBusy(b, true);
    return b;
  };
  switch (p.t) {
    case "prio": {
      const b = button(d, "obeya-btn obeya-prio-btn", "", true, null);
      b.innerHTML = PRIO_SVG;
      b.append("Prioritize");
      b.addEventListener("click", () => {
        closeTicketView(ctx);
        void prioritize(ctx, p.n, p.epic);
      });
      return b;
    }
    case "hold": {
      const b = button(d, "obeya-btn", "Hold", p.on, p.why);
      b.addEventListener("click", () => askHold(ctx, p.n));
      return mark(b, "act:" + p.n + ":hold");
    }
    case "act": {
      const key = "act:" + p.n + ":" + p.act.kind;
      const b = button(d, "obeya-btn" + (p.primary ? " obeya-primary" : ""), p.label, p.on, p.why);
      b.addEventListener("click", () => void pressing(ctx, b, key, async () => void (await act(ctx, p.n, p.act))));
      return mark(b, key);
    }
    case "rel": {
      const key = "move:" + p.n;
      const sel = el(d, "select", "obeya-t-rel");
      sel.setAttribute("aria-label", (p.epic ? "Release of epic #" : "Release of #") + p.n);
      for (const c of p.choices) {
        const o = el(d, "option", null, c.label);
        o.value = c.slot;
        o.defaultSelected = c.slot === p.slot;
        sel.append(o);
      }
      sel.value = p.slot;
      if (busy.has(key)) setBusy(sel, true);
      sel.addEventListener("change", () => {
        const to = sel.value;
        // Until the move is made it shows the release it is in now.
        for (const o of sel.options) o.selected = o.defaultSelected;
        if (to === p.slot || busy.has(key)) return;
        busy.add(key);
        for (const h of room(ctx).rows) if (h.n() === p.n) draw(h);
        setBusy(sel, true);
        void move(ctx, p.n, p.epic, to, null, inSheet).finally(() => {
          busy.delete(key);
          drawAll(ctx);
        });
      });
      const lab = el(d, "label", "obeya-t-rel-l");
      lab.append("Release ", sel);
      return lab;
    }
    case "unread":
      return el(d, "span", "obeya-t-rel-l", p.said);
    case "ships": {
      const s = el(d, "span", "obeya-t-rel-l");
      s.append("Ships with epic ", epicId(d, p.epic), " in " + p.in);
      return s;
    }
    case "preview": {
      const b = button(d, "obeya-btn obeya-try", "Open preview", true, null);
      b.addEventListener("click", () => void preview(ctx, p.url, p.n));
      return b;
    }
    case "pr": {
      const a = el(d, "a", "obeya-btn", "Open the pull request");
      a.href = p.href;
      a.target = "_blank";
      a.rel = "noopener noreferrer";
      return a;
    }
    case "plan": {
      const key = "plan:" + p.n;
      const b = button(d, "obeya-btn", "Ask for a blueprint", !p.why, p.why);
      b.addEventListener("click", () => void pressing(ctx, b, key, () => planEpic(ctx, p.n, p.parts, p.left)));
      return mark(b, key);
    }
    case "front": {
      const key = "front:" + p.n;
      const b = button(d, "obeya-btn", "Move to the front", true, null);
      b.addEventListener("click", () => void pressing(ctx, b, key, () => move(ctx, p.n, true, p.slot, 0, inSheet)));
      return mark(b, key);
    }
    case "close": {
      const b = button(d, "obeya-btn", p.epic ? "Close epic" : "Close ticket", p.on, p.why);
      b.addEventListener("click", () => {
        // The view closes only if the person is still on it once closed.
        const at = routeNow(d);
        askClose(ctx, p.n, p.reasons, b, {
          tickets: () => room(ctx).tickets ?? [],
          closed: async () => {
            closeTicketView(ctx, at);
            await wrote(ctx, p.n);
          },
          said: saidOf,
        });
      });
      return b;
    }
  }
}

/** An epic's number, with its mark. */
function epicId(d: Document, n: number): HTMLElement {
  const s = el(d, "span", "obeya-id obeya-epic-id");
  s.innerHTML = STACK_SVG;
  s.append("#" + n);
  s.title = "Epic #" + n + ", a group of tickets";
  return s;
}

/**
 * The ticket view's actions row for ticket `n` (the sheet pin, U4): the
 * same presses in the same order, with the epic it ships with in the
 * release's place. It is filled as its answers land and shown once it
 * holds a press; it fits itself to one line once it is in the page.
 */
export function actsRow(ctx: ViewCtx, n: number): HTMLElement {
  const d = ctx.document;
  const row = el(d, "div", "obeya-t-actions obeya-in-sheet");
  row.setAttribute("role", "group");
  row.setAttribute("aria-label", "Actions");
  row.hidden = true;
  fillRow(ctx, n, row);
  return row;
}

/**
 * Fills `row`, the ticket view's actions row for ticket `n` that the view
 * made (its pin's seam, U4), as actsRow fills its own. Its first read draws
 * it even before it is in the page: the view puts a row in its pin only
 * once it holds a press.
 */
export function fillRow(ctx: ViewCtx, n: number, row: HTMLElement): void {
  const h: Held = { row, n: () => n, inSheet: true, ctx };
  heldOf.set(row, h);
  // Drawn and fitted once it is in the page, whenever that is; a row let go
  // after it got there is taken back if it comes again, and read again.
  watchPage(ctx);
  room(ctx).rows.add(h);
  if (room(ctx).worlds.has(n)) draw(h);
  void loadAll(ctx).then(() => {
    const first = !h.read && !h.seen;
    h.read = true;
    if (first || !gone(h)) draw(h);
  });
}

// ---- The row under the box ----

/** What the chat on screen is about: a ticket, a filed draft's ticket, or nothing. */
async function aboutOf(ctx: ViewCtx, r: Route): Promise<number | null> {
  const c = r.chat;
  if (!c) return null;
  if (c.n) return c.n;
  if (!c.cid) return null;
  const a = await ctx.source.get("/chats/" + encodeURIComponent(c.cid));
  const chat = a.ok && a.body && typeof a.body === "object" ? (a.body as { chat?: { ticket?: unknown; filed?: unknown } | null }).chat : null;
  // Only a ticket's number goes into a press's address.
  return chat && typeof chat === "object" ? (ticketNumber(chat.ticket) ?? ticketNumber(chat.filed)) : null;
}

/** The presses under the box, for what the chat on screen is about. */
export function mountActs(ctx: ViewCtx, find: FindSeam = pageSeams): void {
  const d = ctx.document;
  const w = d.defaultView;
  const row = d.getElementById("obeya-presses");
  if (!row || !w) return;
  room(ctx).find = find;
  // The ticket view's pin gets its row of presses through the view's seam.
  void find("pinActions").then((pin) => {
    if (pin) (pin as (fill: (n: number, row: HTMLElement) => void) => void)((n, r) => fillRow(ctx, n, r));
  });
  createRoot(() => {
    const read = (): Route => routeFromLocation(w.location, baseOf(d));
    const [route, setRoute] = createSignal(read());
    followRoute(w, setRoute);
    // Read at once, not as a signal: a signal's write shows after the
    // next flush, and the row reads it in the same turn.
    const here = room(ctx);
    const about = (): number | null => here.about;
    const h: Held = { row, n: about, inSheet: false, ctx };
    room(ctx).rows.add(h);
    let asked = 0;
    const settle = async (r: Route): Promise<void> => {
      const mine = ++asked;
      const n = await aboutOf(ctx, r);
      if (mine !== asked) return;
      if (n !== about()) {
        here.about = n;
        draw(h);
      }
      if (n !== null) {
        await loadAll(ctx);
        if (mine === asked) draw(h);
      }
    };
    createEffect(
      () => JSON.stringify(route().chat),
      () => {
        // A chat about something else shows nothing of the last until read.
        h.row.replaceChildren();
        h.row.hidden = true;
        here.about = null;
        void settle(route());
      },
    );
    // The debug output setting turned on or off: every row draws again.
    let first = true;
    createEffect(
      () => debugOn(ctx),
      () => {
        if (first) first = false;
        else drawAll(ctx);
      },
    );
    // A chat with nothing filed yet may file its ticket: as its lines
    // change it is read again.
    const stream = d.getElementById("obeya-stream");
    if (stream) {
      let timer: ReturnType<typeof setTimeout> | null = null;
      new w.MutationObserver(() => {
        const r = route();
        if (!r.chat?.cid || about() !== null) return;
        if (timer) clearTimeout(timer);
        timer = setTimeout(() => void settle(route()), 200);
      }).observe(stream, { childList: true, subtree: true });
    }
  });
  fitRow(row);
}
