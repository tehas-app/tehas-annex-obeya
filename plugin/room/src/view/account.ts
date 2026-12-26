// The account menu (U8): who is signed in, the Commands view, the tour
// again, clearing one's own history (asked first, in the page's confirm
// dialog), and signing out, under the account button the top bar carries
// (the prototype's drawUserMenu, askPurge and purge). It also keeps the
// read of /state for the counts the menu and its question say: the store
// carries the person, the debug setting and the tour's mark, not the
// lists. Counts that could not be read are said to be unknown, never 0.
// In the embedded room view signing out belongs to the host, not to the
// view: the menu draws it as the prototype does, and the press closes the
// menu and asks nothing of the annex.
import type { Answer, Route, Source, StateBody, ViewCtx } from "./types.js";
import { createRoot, html } from "./solid.js";
import { DOWN, doneOf, staysOf } from "./text.js";
import { baseOf, routeFromLocation, writeRoute } from "./route.js";
import { reloadChats } from "./side.js";
import { startTour } from "./tour.js";

/** What /state says beyond the store's fields: the lists the menu counts. */
export interface PersonState extends StateBody {
  chats?: unknown[];
  pins?: unknown[];
  recent?: unknown[];
}

/** One read of /state per source, the one on its way, and its answer once it is in. */
const reads = new WeakMap<Source, Promise<PersonState | null>>();
const going = new WeakMap<Source, Promise<PersonState | null>>();
const known = new WeakMap<Source, PersonState | null>();

/**
 * The person's state as /state last said it, read once per source and
 * shared; `again` reads it anew (as the menu opens and before a clearing),
 * and a read that failed is made again at the next ask. A read still on
 * its way serves every such ask made meanwhile, so asks never overlap.
 * `fresh` always sends a new read, made after what came before it (after
 * a clearing): it takes over from a read on its way, and an older read
 * that lands later answers with the newer one, so an older answer never
 * stands over a newer one. Null when it could not be read: what is not
 * read is never guessed.
 * @param {ViewCtx} ctx @param {boolean} [again] @param {boolean} [fresh]
 */
export function personState(ctx: ViewCtx, again = false, fresh = false): Promise<PersonState | null> {
  const on = going.get(ctx.source);
  if (on && !fresh) return on;
  let p = reads.get(ctx.source);
  const failed = known.has(ctx.source) && known.get(ctx.source) === null;
  if (p === undefined || again || failed || fresh) {
    const mine: Promise<PersonState | null> = ctx.source.get("/state").then((a: Answer) => {
      const s = a.ok && a.body !== null && typeof a.body === "object" ? (a.body as PersonState) : null;
      if (going.get(ctx.source) === mine) going.delete(ctx.source);
      // A newer read took over while this one was on its way: its answer stands.
      const newer = reads.get(ctx.source);
      if (newer && newer !== mine) return newer;
      known.set(ctx.source, s);
      return s;
    });
    p = mine;
    reads.set(ctx.source, p);
    going.set(ctx.source, p);
  }
  return p;
}

/** The person's state if its answer is in already, else null. @param {ViewCtx} ctx */
export function personKnown(ctx: ViewCtx): PersonState | null {
  return known.get(ctx.source) ?? null;
}

/**
 * What a call that failed says to the person: the annex's own reason for
 * a refusal, and the words for what cannot be read when the call was
 * lost or the route is not there. @param {Answer} a
 */
export function whyOf(a: Answer): string {
  const b = a.body as { error?: unknown } | null;
  return a.status !== 0 && a.status !== 404 && b && typeof b.error === "string" && b.error ? b.error : DOWN;
}

const COMMANDS_ICON = (): Element =>
  html`<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M5 12.5 11 3.5" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/></svg>`;
const TOUR_ICON = (): Element =>
  html`<svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="8" r="5.8" stroke="currentColor" stroke-width="1.4" fill="none"/><path d="m10.2 5.8-1.3 3.1-3.1 1.3 1.3-3.1z" stroke="currentColor" stroke-width="1.3" fill="none" stroke-linejoin="round"/></svg>`;
const BIN_ICON = (): Element =>
  html`<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3 4.5h10M6.5 4.5V3h3v1.5M4.5 4.5l.6 8.5h5.8l.6-8.5M7 7v4M9 7v4" stroke="currentColor" stroke-width="1.4" fill="none" stroke-linecap="round" stroke-linejoin="round"/></svg>`;
const BYE_ICON = (): Element =>
  html`<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M6 3H3.5v10H6M10 5l3 3-3 3M13 8H6.5" stroke="currentColor" stroke-width="1.5" fill="none" stroke-linecap="round" stroke-linejoin="round"/></svg>`;

/** How many a list /state named holds, 0 when it named none. @param {unknown} v */
const count = (v: unknown): number => (Array.isArray(v) ? v.length : 0);

/**
 * The chats whose draft is not filed yet: open, kept or unreadable, as
 * the clearing removes every draft that was not filed. @param {unknown} v
 */
const drafts = (v: unknown): number =>
  Array.isArray(v)
    ? v.filter((c) => {
        const d = !!c && typeof c === "object" ? (c as { draft?: unknown }).draft : undefined;
        return typeof d === "string" && d !== "none" && d !== "filed";
      }).length
    : 0;

/** The menu's note: the counts as read, or that they could not be. @param {PersonState | null} s */
const noteOf = (s: PersonState | null): string =>
  s ? count(s.chats) + " chats and " + count(s.recent) + " recently opened tickets" : "Your chats and recently opened tickets could not be counted now.";

/** The menu's own drawing, once mounted: the tour opens and closes it quietly. */
let drawMenu: ((open: boolean, focus?: boolean) => void) | null = null;

/**
 * Opens or closes the account menu without a press, and without taking
 * the focus: the tour's step on the account shows it, and leaves it as it
 * was. Writes no address. @param {boolean} open
 */
export function showAccountMenu(open: boolean): void {
  drawMenu?.(open, false);
}

/** Whether the account menu is open now. @param {Document} d */
export function accountMenuOpen(d: Document): boolean {
  const pop = d.getElementById("obeya-user-pop");
  return !!pop && !pop.hidden;
}

/**
 * Asks first, then clears the person's history in this factory alone: the
 * relay roots the call at the factory the view was opened for. What goes
 * is said in the question's own words, as the confirm has no list. A
 * clearing that cannot be made says so and keeps everything.
 * Resolves with whether the history was cleared. @param {ViewCtx} ctx
 */
export async function askPurge(ctx: ViewCtx): Promise<boolean> {
  // The counts as they are now, read again: chats made since the page
  // opened count too. What could not be read is said to be unknown.
  const s = await personState(ctx, true);
  const login = ctx.store.state.login;
  const who = "This removes, for " + (login ? "@" + login : "you") + " only: ";
  let what: string;
  if (s) {
    const open = drafts(s.chats);
    const gone = [
      count(s.chats) + " chats, with everything said in them",
      open ? open + " unfiled draft" + (open === 1 ? "" : "s") : null,
      count(s.pins) + " pinned chats",
      count(s.recent) + " recently opened tickets",
    ].filter((x): x is string => x !== null);
    what = who + gone.join(", ") + ".";
  } else {
    what = who + "all your chats, with everything said in them, your unfiled drafts, your pinned chats and your recently opened tickets. How many could not be counted now.";
  }
  const yes = await ctx.confirm({
    title: "Clear all your history?",
    what,
    why: "None of this is part of any ticket or logbook, so once it is cleared it cannot be brought back.",
    note: "Tickets, comments and logbooks stay just as they are. Your anchored menus stay too.",
    yes: "Clear all my history",
    no: "Keep my history",
    danger: true,
  });
  if (!yes) return false;
  const a = await ctx.source.request("POST", "/history/clear", JSON.stringify({ confirm: "clear" }));
  if (!a.ok) {
    ctx.toast(whyOf(a));
    return false;
  }
  ctx.toast(doneOf(a, "Your history is cleared. No ticket changed."), staysOf(a));
  // The side and the search read the chats again, so the cleared ones are gone from both.
  reloadChats();
  // What needs the person changes with the chats gone: the store hears
  // the state anew, and the menu's counts with it, from a read sent after
  // the clearing even when one sent before it is still on its way.
  const after = await personState(ctx, true, true);
  if (after) ctx.store.actions.patch({ needs: after.needs ?? [] });
  return true;
}

/** The account menu under the account button. */
export function mountAccount(ctx: ViewCtx): void {
  const d = ctx.document;
  const w = d.defaultView;
  const btn = d.getElementById("obeya-user");
  const pop = d.getElementById("obeya-user-pop");
  const wrap = d.getElementById("obeya-usermenu") ?? pop;
  if (!btn || !pop || !wrap) return;
  void personState(ctx);
  createRoot(() => {
    // A press is a native listener: the kit's Solid delegates a click only
    // for a tree it renders as a whole, as side.ts says.
    const item = (icon: () => Element, text: string, fn: () => void): HTMLButtonElement => {
      const b = html`<button class="obeya-up-item" type="button" role="menuitem">${icon()}${text}</button>` as HTMLButtonElement;
      b.addEventListener("click", () => {
        draw(false);
        fn();
      });
      return b;
    };
    const commands = (): void => {
      if (!w) return;
      const base = baseOf(d);
      const r: Route = { ...routeFromLocation(w.location, base), view: "commands" };
      writeRoute(w.history, w.location, r, "push", base);
    };
    const draw = (open: boolean, focus = true): void => {
      pop.hidden = !open;
      btn.setAttribute("aria-expanded", String(open));
      if (!open) {
        pop.replaceChildren();
        return;
      }
      const login = ctx.store.state.login;
      const said = known.has(ctx.source) ? noteOf(personKnown(ctx)) : "Counting your chats and recently opened tickets…";
      const note = html`<p class="obeya-up-note">${said}</p>` as HTMLElement;
      // The counts as the menu opens: read again, and the note follows.
      void personState(ctx, true).then((s) => {
        if (note.isConnected) note.textContent = noteOf(s);
      });
      pop.replaceChildren(
        html`<div class="obeya-up-head"><i class="obeya-up-av">${login.slice(0, 1).toUpperCase()}</i><div><b>${login ? "@" + login : ""}</b><small>Signed in</small></div></div>`,
        item(COMMANDS_ICON, "Commands…", commands),
        item(TOUR_ICON, "Take the tour", () => startTour(btn)),
        item(BIN_ICON, "Clear my history…", () => void askPurge(ctx)),
        note,
        d.createElement("hr"),
        // Signing out is the host's in the embedded room view: the view has
        // no way to the person's session, and the host offers it no hook
        // yet. The item stays as the prototype draws it and asks nothing.
        item(BYE_ICON, "Sign out", () => {}),
      );
      if (focus) (pop.querySelector(".obeya-up-item") as HTMLElement | null)?.focus();
    };
    drawMenu = draw;
    btn.addEventListener("click", (e) => {
      e.stopPropagation();
      draw(!!pop.hidden);
    });
    d.addEventListener("click", (e) => {
      if (!pop.hidden && !wrap.contains(e.target as Node)) draw(false);
    });
    d.addEventListener("keydown", (e) => {
      if (e.key === "Escape" && !pop.hidden) {
        draw(false);
        btn.focus();
      }
    });
  });
}
