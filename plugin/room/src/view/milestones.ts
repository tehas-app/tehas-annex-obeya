// The Milestones menu, the top bar's Milestones button and the no-board
// state (U2). The button names the current release once the releases are
// read, says so when they cannot be read (OB-109) and says a factory plans
// none in industry's words (OB-120), never a placeholder. The menu shows
// each release with its tickets and the press that opens the Milestones
// view: it writes the address (view=milestones), which the board (U1)
// follows. When there is no board to draw (a factory that plans no
// releases, or releases that cannot be read), the sheet is this file's:
// industry's sentence, and nothing to drag or plan (hard rule 4). The
// prototype's megaMilestones, drawPipe's button and drawNoBoard
// (index.html 4211-4229, 4299-4358), the 1.x mega model's Milestones.

import type { Route, Ticket, TicketsBody, ViewCtx } from "./types.js";
import { createEffect, createRoot, createSignal, html, insert } from "./solid.js";
import { drawnIn } from "./note.js";
import { minor } from "./text.js";
import { baseOf, followRoute, routeFromLocation, writeRoute } from "./route.js";
import { firstRead, lookOnly, onReleases, pageGone, readReleases, releasesNow } from "./releases.js";
import type { Releases, Slot, SlotTicket } from "./releases.js";

/** Rows a release shows in the menu; "View all" for the rest. */
const ROWS = 3;

/** A release ticket's stage as the stage colours name it, from /tickets when read. */
type Row = { n: number; title: string; stage: string; words: string };

/** The stage key of a release ticket that /tickets does not name. @param {SlotTicket} t */
const keyOf = (t: SlotTicket): string => ({ finished: "ship", underway: "build", review: "review", open: "queue" } as Record<string, string>)[t.stage] ?? "stop";
const WORDS: Record<string, string> = { ship: "Done", build: "Being built", review: "In review", queue: "Queued", stop: "Waiting" };

/** A release's tickets as rows, the open in their order and the finished last. @param {Slot} s @param {Map<number, Ticket>} known */
export function rowsOf(s: Slot, known: Map<number, Ticket>): Row[] {
  const all = s.units.flatMap((u) => u.tickets).map((t) => {
    const k = known.get(t.issue) as (Ticket & { says?: string }) | undefined;
    const stage = k?.stage ?? keyOf(t);
    return { n: t.issue, title: k?.title ?? t.title, stage, words: k?.says ?? WORDS[stage] ?? "" };
  });
  return all.filter((t) => t.stage !== "ship").concat(all.filter((t) => t.stage === "ship"));
}

/** A release as a bar: finished, in progress, in line, waiting. @param {Row[]} ts */
export function segsOf(ts: Row[]): [string, number, string][] {
  const by = (st: string[]): number => ts.filter((t) => st.includes(t.stage)).length;
  return [["obeya-s-ship", by(["ship"]), "finished"], ["obeya-s-build", by(["plan", "build", "review"]), "in progress"],
    ["obeya-s-queue", by(["queue"]), "in line"], ["obeya-s-stop", by(["stop", "idea"]), "waiting on someone"]];
}

/** The thin bar in the stage colours. @param {[string, number, string][]} segs */
function miniBar(segs: [string, number, string][]): HTMLElement {
  const mini = html`<span class="obeya-mini" aria-hidden="true"></span>` as HTMLElement;
  for (const [cls, n] of segs) {
    if (!n) continue;
    const i = html`<i class=${cls}></i>` as HTMLElement;
    i.style.flex = String(n);
    mini.append(i);
  }
  return mini;
}

/** What the top bar's button says of the releases. */
export interface ButtonSays {
  word: string;
  tag: string;
  title: string;
  label: string;
}

/**
 * The button's words: the current release's minor once read; Unreadable
 * with the page's sentence when the releases cannot be read; a dash with
 * industry's sentence when none are planned; nothing of a release while
 * the first read is out (never "not read yet").
 * @param {Releases} r
 */
export function buttonSays(r: Releases): ButtonSays {
  if (r.kind === "unread") return { word: "", tag: "Unreadable", title: r.said, label: "Milestones. " + r.said };
  if (r.kind === "none") return { word: "Current ", tag: "–", title: r.said, label: "Milestones. " + r.said };
  if (r.kind === "unknown") return { word: "", tag: "", title: "", label: "Milestones" };
  const cur = r.body.slots.find((s) => s.slot === "current")?.title ?? null;
  const next = r.body.slots.find((s) => s.slot === "next");
  const segs = next ? segsOf(rowsOf(next, new Map())) : [];
  const working = next?.title ? " Working on " + next.title + ": " + segs.map(([, n, w]) => n + " " + w).join(", ") : "";
  if (!cur) return { word: "", tag: "No release yet", title: "No release yet." + working, label: "Milestones. No release yet" };
  return { word: "Current ", tag: minor(cur), title: "Current release: " + cur + "." + working, label: "Milestones. Current release: " + cur };
}

// ---- The menu, in #obeya-mega ----

/** Whether the Milestones menu is the one #obeya-mega shows now. */
let menuOpen = false;

/** The route on screen; none once the page is gone, whose address throws when read. @param {ViewCtx} ctx */
const routeNow = (ctx: ViewCtx): Route | null => {
  const w = ctx.document.defaultView;
  return w && !pageGone(ctx) ? routeFromLocation(w.location, baseOf(ctx.document)) : null;
};

/** Writes the route on screen with `change` made. @param {ViewCtx} ctx @param {Partial<Route>} change @param {"push" | "replace"} mode */
function go(ctx: ViewCtx, change: Partial<Route>, mode: "push" | "replace"): void {
  const w = ctx.document.defaultView, r = routeNow(ctx);
  if (!w || !r) return;
  const base = baseOf(ctx.document);
  writeRoute(w.history, w.location, { ...r, ...change }, mode, base);
}

/** Opens the Milestones view: the address names it, and the board (U1) follows the address. @param {ViewCtx} ctx */
export function openMilestones(ctx: ViewCtx): void {
  go(ctx, { view: "milestones", plan: false }, "push");
}

/** Closes the menu when it is the Milestones one. @param {ViewCtx} ctx @param {boolean} [focus] */
export function closeMenu(ctx: ViewCtx, focus = false): void {
  const d = ctx.document, box = d.getElementById("obeya-mega"), btn = d.getElementById("obeya-milestones");
  if (!menuOpen) return;
  menuOpen = false;
  btn?.setAttribute("aria-expanded", "false");
  if (box) {
    box.hidden = true;
    box.replaceChildren();
  }
  const scrim = d.getElementById("obeya-scrim");
  if (scrim) scrim.hidden = true;
  if (focus) btn?.focus();
}

/** One press of the menu: the menu closes first, then the press acts. @param {ViewCtx} ctx @param {string} cls @param {string} text @param {() => void} fn */
function menuPress(ctx: ViewCtx, cls: string, text: string, fn: () => void): HTMLButtonElement {
  const b = html`<button class=${cls} type="button">${text}</button>` as HTMLButtonElement;
  b.addEventListener("click", (e) => {
    e.stopPropagation();
    closeMenu(ctx);
    fn();
  });
  return b;
}

/** The menu's content for the releases as they stand. @param {ViewCtx} ctx @param {Releases} r @param {Map<number, Ticket>} known */
export function menuOf(ctx: ViewCtx, r: Releases, known: Map<number, Ticket>): Node[] {
  const head = (sub: string): HTMLElement => {
    const h = html`<div class="obeya-mega-head"><div><h2>Milestones</h2><p>${sub}</p></div></div>` as HTMLElement;
    const acts = html`<div class="obeya-mega-actions"></div>` as HTMLElement;
    acts.append(
      menuPress(ctx, "obeya-btn", "Open the Milestones view", () => openMilestones(ctx)),
      menuPress(ctx, "obeya-btn obeya-primary", "View all tickets", () => go(ctx, { view: null, plan: false, list: { kind: "release", release: "all" } }, "push")),
    );
    h.append(acts);
    return h;
  };
  // Releases that cannot be read are said so, never waited for (OB-109),
  // and none planned in industry's words (OB-120).
  if (r.kind === "unread" || r.kind === "none") return [head("Below, the releases and the tickets in each."), html`<p class="obeya-col-none">${r.said}</p>` as Node];
  if (r.kind === "unknown") return [head("Below, the releases and the tickets in each.")];
  const cur = r.body.slots.find((s) => s.slot === "current")?.title;
  const lead = (cur ? "Current release: " + cur + ", which takes patches. " : "No release yet. ") + "Below, the releases and the tickets in each.";
  const grid = html`<div class="obeya-mega-grid obeya-cols-3"></div>` as HTMLElement;
  for (const s of r.body.slots) {
    const rows = rowsOf(s, known), segs = segsOf(rows);
    const col = html`<section class="obeya-mega-col obeya-rel-col"><div class="obeya-col-head"><b>${s.title ?? (s.slot === "current" ? "No release yet" : "Cannot read this release")}</b><span class="obeya-col-when">${s.slot}</span></div></section>` as HTMLElement;
    const bar = miniBar(segs);
    bar.classList.add("obeya-big");
    col.append(bar, html`<p class="obeya-col-about">${segs[0]![1] + " of " + rows.length + " tickets finished"}</p>` as Node);
    for (const t of rows.slice(0, ROWS)) {
      const row = menuPress(ctx, "obeya-mega-row obeya-s-" + t.stage, "", () => go(ctx, { chat: { n: t.n }, view: null, plan: false, list: null, q: "", m: null }, "push"));
      row.title = t.title;
      row.append(html`<span class="obeya-id">${"#" + t.n}</span>` as Node, html`<span class="obeya-t">${t.title}</span>` as Node);
      if (t.words) row.append(html`<span class="obeya-m">${t.words}</span>` as Node);
      col.append(row);
    }
    if (rows.length > ROWS && (s.slot === "current" || s.slot === "next" || s.slot === "backlog")) {
      col.append(menuPress(ctx, "obeya-col-all", "View all " + rows.length + " tickets", () => go(ctx, { view: null, plan: false, list: { kind: "release", release: s.slot } }, "push")));
    }
    grid.append(col);
  }
  return [head(lead), grid];
}

// ---- The no-board state, in #obeya-sheet ----

/** What this file drew in a sheet: its head, every node, and whether it set the sheet wide. */
type Own = { head: HTMLElement; nodes: Node[]; wide: boolean };
const own = new WeakMap<Element, Own>();
const sheetOf = (ctx: ViewCtx): HTMLDialogElement | null => ctx.document.getElementById("obeya-sheet") as HTMLDialogElement | null;

/** Whether the sheet holds a drawing that is not this file's (the board, U1's). @param {Element} sheet */
const othersIn = (sheet: Element): boolean => {
  const mine = own.get(sheet)?.nodes ?? [];
  return drawnIn(sheet).some((c) => !mine.includes(c));
};

/**
 * Takes away what this file drew in the sheet (the no-board, or the board
 * the tour shows), and only that: the sheet stays open, and what another
 * drew there stays.
 * @param {ViewCtx} ctx
 */
export function clearNoBoard(ctx: ViewCtx): void {
  const sheet = sheetOf(ctx), mine = sheet ? own.get(sheet) : undefined;
  if (!sheet || !mine) return;
  own.delete(sheet);
  for (const n of mine.nodes) n.parentNode?.removeChild(n);
  // The width stays while another's drawing is in the sheet: it is that one's now.
  if (mine.wide && !drawnIn(sheet).length) sheet.classList.remove("obeya-wide");
}

/**
 * Whether the sheet shows this file's own drawing now: the no-board, or
 * the board the tour shows (both keep their head here, and sync and the
 * sheet's close read this for either).
 * @param {ViewCtx} ctx
 */
export const showsNoBoard = (ctx: ViewCtx): boolean => {
  const sheet = sheetOf(ctx), head = sheet ? own.get(sheet)?.head : undefined;
  return !!sheet && !!head && sheet.contains(head);
};

/** Closes the sheet this file drew in, and the address says so. @param {ViewCtx} ctx */
function closeNoBoard(ctx: ViewCtx): void {
  const sheet = ctx.document.getElementById("obeya-sheet") as HTMLDialogElement | null;
  if (sheet?.open) sheet.close();
}

/**
 * The board of a factory that plans no releases, or whose releases cannot
 * be read: industry's sentence or the page's, and nothing to drag or plan.
 * Releases that cannot be read show no release, no column and no ticket
 * (OB-57, OB-117); the board's own placeholder is left empty. Never drawn
 * over a drawing that is not this file's: a board already drawn stays, and
 * this returns false.
 * @param {ViewCtx} ctx @param {{ kind: "none" | "unread", said: string }} r
 */
export function drawNoBoard(ctx: ViewCtx, r: { kind: "none" | "unread"; said: string }): boolean {
  const sheet = ctx.document.getElementById("obeya-sheet") as HTMLDialogElement | null;
  if (!sheet || othersIn(sheet)) return false;
  clearNoBoard(ctx);
  const h2 = html`<h2>Milestones</h2>` as HTMLElement;
  h2.id = "obeya-sheet-title";
  const close = html`<button class="obeya-close" type="button" aria-label="Close">${"×"}</button>` as HTMLButtonElement;
  close.addEventListener("click", () => closeNoBoard(ctx));
  const hd = html`<div><div class="obeya-sheet-meta"></div></div>` as HTMLElement;
  hd.prepend(h2);
  const head = html`<div class="obeya-sheet-head"></div>` as HTMLElement;
  head.append(hd, close);
  const body = html`<div class="obeya-sheet-body obeya-board-body"></div>` as HTMLElement;
  const wide = !sheet.classList.contains("obeya-wide");
  sheet.classList.add("obeya-wide");
  let nodes: Node[];
  if (r.kind === "unread") {
    body.append(html`<p class="obeya-no-comments">${r.said}</p>` as Node, html`<div class="obeya-board-cols"></div>` as Node);
    nodes = [head, body];
  } else {
    body.append(html`<p class="obeya-board-none">${r.said}</p>` as Node);
    const done = html`<button class="obeya-btn" type="button">Done</button>` as HTMLButtonElement;
    done.addEventListener("click", () => closeNoBoard(ctx));
    const foot = html`<div class="obeya-sheet-foot"><span></span></div>` as HTMLElement;
    foot.append(done);
    nodes = [head, body, foot];
  }
  own.set(sheet, { head, nodes, wide });
  sheet.append(...nodes);
  if (!sheet.open) sheet.showModal();
  return true;
}

// ---- The board's own no-board, said in its body ----

/** What the board (U1) hands this file by name: its drawings, its read, and its close. */
type BoardSeams = {
  onBoardDrawn: (fn: (cols: HTMLElement[]) => void) => () => void;
  boardRead: () => { kind: string; said?: string };
  closeBoard?: (ctx: ViewCtx) => void;
};

/** What this file said in the board's own drawing: the sentence, and Done for none planned. */
const said = new WeakMap<Element, Node[]>();

/** Takes away what this file said in the board's drawing, and only that. @param {Element} sheet */
function clearSaid(sheet: Element): void {
  for (const n of said.get(sheet) ?? []) n.parentNode?.removeChild(n);
  said.delete(sheet);
}

/**
 * Says why there is no board in the board's own drawing: when the board
 * (U1) has drawn its head and an empty body for a factory that plans none
 * or for releases that cannot be read, this file puts industry's sentence
 * or the page's into that body, and a Done under it for a factory that
 * plans none (OB-57, OB-117, OB-120). Releases that cannot be read get no
 * foot. Says whether it said so; a body that is not empty, or a read that
 * has a board, is left as it is.
 * @param {ViewCtx} ctx @param {BoardSeams} seams
 */
export function sayNoBoard(ctx: ViewCtx, seams: BoardSeams): boolean {
  const sheet = sheetOf(ctx), r = seams.boardRead();
  if (!sheet || pageGone(ctx) || (r.kind !== "none" && r.kind !== "unread") || typeof r.said !== "string") return false;
  const body = [...sheet.children].find((c) => c.classList.contains("obeya-board-body") && !own.get(sheet)?.nodes.includes(c));
  if (!body || body.childNodes.length) return false;
  clearSaid(sheet);
  let nodes: Node[];
  if (r.kind === "unread") {
    const p = html`<p class="obeya-no-comments">${r.said}</p>` as Node;
    body.append(p);
    nodes = [p];
  } else {
    const p = html`<p class="obeya-board-none">${r.said}</p>` as Node;
    body.append(p);
    const done = html`<button class="obeya-btn" type="button">Done</button>` as HTMLButtonElement;
    done.addEventListener("click", () => (seams.closeBoard ? seams.closeBoard(ctx) : closeNoBoard(ctx)));
    const foot = html`<div class="obeya-sheet-foot"><span></span></div>` as HTMLElement;
    foot.append(done);
    sheet.append(foot);
    nodes = [p, foot];
  }
  said.set(sheet, nodes);
  return true;
}

/**
 * Finds the board's seams by their names, never by a static import, and
 * says in the board's drawing why there is none each time it draws one.
 * A board part that lacks them is said on the console, never passed over
 * in silence. What this starts stops once the page is gone.
 * @param {ViewCtx} ctx
 */
async function followBoard(ctx: ViewCtx): Promise<void> {
  let m: Record<string, unknown> | null = null;
  try {
    m = (await import("./board.js")) as unknown as Record<string, unknown>;
  } catch (e) {
    console.error("the board's seams would not load", e);
    return;
  }
  if (pageGone(ctx)) return;
  const missing = ["onBoardDrawn", "boardRead"].filter((k) => typeof m?.[k] !== "function");
  if (missing.length) {
    console.error("the board's seams are not there: " + missing.join(", "));
    return;
  }
  const seams = { onBoardDrawn: m.onBoardDrawn, boardRead: m.boardRead, closeBoard: typeof m.closeBoard === "function" ? m.closeBoard : undefined } as BoardSeams;
  const stop = seams.onBoardDrawn((cols) => {
    if (pageGone(ctx)) {
      stop();
      return;
    }
    // A board drawn whole has replaced all of the sheet: nothing said is left.
    const sheet = sheetOf(ctx);
    if (cols.length) {
      if (sheet && !(said.get(sheet) ?? []).some((n) => n.isConnected)) said.delete(sheet);
      return;
    }
    // The board calls this while still in its synchronous drawing, and its
    // read is a signal, whose write its readers see only on the next flush:
    // it is read a turn later, once that has passed.
    ctx.document.defaultView?.setTimeout(() => {
      if (!pageGone(ctx)) sayNoBoard(ctx, seams);
    }, 0);
  });
  // The board may have drawn before its seams were found.
  sayNoBoard(ctx, seams);
}

// ---- The board the tour shows, in #obeya-sheet ----

/** The page this file is mounted on, for the tour's hook, which is given none. */
let mounted: ViewCtx | null = null;
/** Whether the sheet shows the board the tour asked for, with no address of its own. */
let quiet = false;

/**
 * The board the tour shows: the releases' columns and their tickets, and
 * the Auto release press, off, to look at only, and no release press
 * (its body is marked by lookOnly); skeleton columns while the first read
 * is out, and the no-board when there are none or they cannot be read.
 * Never drawn over a drawing that is not this file's: when one is in the
 * sheet when the releases are read again, what this drew goes, with the
 * width it set; once that drawing leaves and the sheet empties, the
 * tour's board is drawn again.
 * @param {ViewCtx} ctx
 */
function drawQuiet(ctx: ViewCtx): void {
  const sheet = sheetOf(ctx), now = releasesNow();
  if (!sheet) return;
  // Another's drawing came into the sheet: this one gives way to it.
  if (othersIn(sheet)) {
    const mine = own.get(sheet);
    clearNoBoard(ctx);
    // The width this set goes with it: the other drawing sets its own.
    if (mine?.wide) sheet.classList.remove("obeya-wide");
    return;
  }
  if (now.kind === "none" || now.kind === "unread") {
    drawNoBoard(ctx, now);
    return;
  }
  clearNoBoard(ctx);
  const h2 = html`<h2>Milestones</h2>` as HTMLElement;
  h2.id = "obeya-sheet-title";
  const close = html`<button class="obeya-close" type="button" aria-label="Close">${"×"}</button>` as HTMLButtonElement;
  close.addEventListener("click", () => closeNoBoard(ctx));
  const cur = now.kind === "read" ? now.body.slots.find((x) => x.slot === "current")?.title : undefined;
  const hd = html`<div><div class="obeya-sheet-meta">${cur ? "Current release: " + cur + ", which takes patches." : ""}</div></div>` as HTMLElement;
  hd.prepend(h2);
  // The Auto release press the tour points at; off, as this board is only to look at.
  const auto = html`<button class="obeya-btn obeya-auto" type="button" disabled>Auto release</button>` as HTMLButtonElement;
  auto.title = "Open the Milestones view to propose a plan for the next release";
  const head = html`<div class="obeya-sheet-head"></div>` as HTMLElement;
  head.append(hd, auto, close);
  const cols = html`<div class="obeya-board-cols"></div>` as HTMLElement;
  if (now.kind === "read") {
    for (const x of now.body.slots) {
      const col = html`<section class="obeya-board-col"><div class="obeya-ms-top"><h3>${x.title ?? ""}</h3><span class="obeya-ms-when">${x.slot}</span></div></section>` as HTMLElement;
      col.setAttribute("aria-label", x.title ?? x.slot);
      const list = html`<ol class="obeya-board-list"></ol>` as HTMLElement;
      for (const r of rowsOf(x, new Map())) {
        const li = html`<li class="obeya-board-card"><span class="obeya-id">${"#" + r.n}</span> <span class="obeya-t">${r.title}</span></li>` as HTMLElement;
        li.setAttribute("data-obeya-n", String(r.n));
        list.append(li);
      }
      col.append(list);
      cols.append(col);
    }
  } else {
    for (let i = 0; i < 3; i++) cols.append(html`<div class="obeya-board-col"><div class="obeya-skel-wrap obeya-tall" aria-busy="true"><div class="obeya-skel"></div></div></div>` as Node);
  }
  const body = html`<div class="obeya-sheet-body obeya-board-body"></div>` as HTMLElement;
  // Marked only to look at: the release presses (releases.ts) leave its columns alone.
  lookOnly(body);
  body.append(cols);
  const wide = !sheet.classList.contains("obeya-wide");
  sheet.classList.add("obeya-wide");
  own.set(sheet, { head, nodes: [head, body], wide });
  sheet.append(head, body);
  if (!sheet.open) sheet.showModal();
}

/**
 * The tour's hook (U8 finds it by this name): shows the Milestones board
 * in the sheet, or hides the one it showed, and never writes the address.
 * One call does it; a second call of the same kind does nothing more. A
 * sheet that holds another's drawing, or the Milestones view the address
 * opened, is left as it is, and hiding takes away only what showing drew.
 * @param {boolean} on
 */
export function showBoard(on: boolean): void {
  const ctx = mounted, sheet = ctx ? sheetOf(ctx) : null;
  if (!ctx || !sheet) return;
  if (on) {
    if (quiet || (sheet.open && (othersIn(sheet) || showsNoBoard(ctx) || routeNow(ctx)?.view === "milestones"))) return;
    quiet = true;
    drawQuiet(ctx);
    void firstRead(ctx);
    return;
  }
  if (!quiet) return;
  quiet = false;
  clearNoBoard(ctx);
  if (sheet.open && !drawnIn(sheet).length) sheet.close();
}

/**
 * The page's window as followRoute reads it. While the page is open it is
 * the window itself; once the page is gone (its window shut) it answers
 * an empty address in place of the shut window's, which throws when read,
 * so a write on a location kept from before the shut reaches the follower
 * and the follower stops there without reading anything of the page.
 * @param {ViewCtx} ctx @param {Window} w
 */
function followed(ctx: ViewCtx, w: Window): Window {
  const none = { pathname: "/", search: "", hash: "" };
  return {
    get document() {
      return w.document;
    },
    get location() {
      return pageGone(ctx) ? none : w.location;
    },
    addEventListener: w.addEventListener.bind(w),
    removeEventListener: w.removeEventListener.bind(w),
  } as unknown as Window;
}

/**
 * Mounts the button, the menu and the no-board state. The releases are
 * read once here and by the presses (releases.ts readReleases), and every
 * read draws the button again. A page that is gone before this mounts
 * (shut while the room was still loading) gets nothing: no drawing, no
 * read and no follower of its address.
 * @param {ViewCtx} ctx
 */
export function mountMilestones(ctx: ViewCtx): void {
  if (pageGone(ctx)) return;
  createRoot(() => {
    const d = ctx.document, w = d.defaultView;
    const btn = d.getElementById("obeya-milestones");
    const box = d.getElementById("obeya-mega");
    const sheet = d.getElementById("obeya-sheet") as HTMLDialogElement | null;
    mounted = ctx;
    quiet = false;
    const [rel, setRel] = createSignal<Releases>(releasesNow(), { equals: false });
    // Read straight, not through a signal: a write is seen by a signal's
    // readers only on the next flush, and these are read right after.
    let known = new Map<number, Ticket>();
    if (btn) {
      insert(btn, () => {
        const s = buttonSays(rel());
        const tag = s.tag ? html`<span class="obeya-live-tag"><i></i><span class="obeya-lt-word">${s.word}</span>${s.tag}</span>` : null;
        return [html`<span class="obeya-nl">Milestones</span>`, tag, html`<span class="obeya-caret">${"▾"}</span>`];
      });
      createEffect(
        () => buttonSays(rel()),
        (s: ButtonSays) => {
          if (s.title) btn.title = s.title;
          else btn.removeAttribute("title");
          btn.setAttribute("aria-label", s.label);
        },
      );
      btn.addEventListener("click", (e) => {
        e.stopPropagation();
        if (menuOpen && box && !box.hidden) {
          closeMenu(ctx);
          return;
        }
        openMenu();
      });
    }

    /** Draws the menu while it is open. */
    const drawMenu = (): void => {
      if (!menuOpen || !box) return;
      box.replaceChildren(...menuOf(ctx, releasesNow(), known));
    };
    const openMenu = (): void => {
      if (!box) return;
      // Another menu in the region (U3's Tasks or Pins) gives way.
      for (const id of ["obeya-tasks-btn", "obeya-pins-btn"]) d.getElementById(id)?.setAttribute("aria-expanded", "false");
      menuOpen = true;
      btn?.setAttribute("aria-expanded", "true");
      box.setAttribute("aria-label", "Milestones");
      const top = btn?.closest("header")?.getBoundingClientRect().bottom;
      if (typeof top === "number" && top > 0) box.style.top = top + 10 + "px";
      box.hidden = false;
      const scrim = d.getElementById("obeya-scrim");
      if (scrim) scrim.hidden = false;
      drawMenu();
      void readReleases(ctx);
      void ctx.source.get("/tickets").then(
        (a) => {
          const rows = a.ok && a.body !== null && typeof a.body === "object" ? ((a.body as TicketsBody).tickets ?? []) : [];
          known = new Map(rows.map((t) => [t.n, t]));
          if (!pageGone(ctx)) drawMenu();
        },
        // An ask that throws leaves the tickets as last read: the menu
        // draws from the releases alone, and nothing throws unheard.
        () => {},
      );
    };
    d.getElementById("obeya-scrim")?.addEventListener("click", () => closeMenu(ctx));
    d.addEventListener("keydown", (e) => {
      if (e.key === "Escape" && menuOpen && !d.querySelector("dialog[open]")) closeMenu(ctx, true);
    });

    /**
     * The sheet follows the address and the releases: no board to draw, this
     * file draws why. A board drawn already is left as it is (a failed read
     * says so on the top bar's button); releases read again take away the
     * no-board this file drew, and a step away from the view clears it.
     */
    const sync = (): void => {
      // A page shut while a read or a task was out: nothing is left to follow.
      if (pageGone(ctx)) return;
      const r = routeNow(ctx), now = releasesNow();
      if (quiet) {
        // The board the tour shows follows the releases until the address
        // names the view, which then is the address's.
        if (r?.view !== "milestones") {
          if (sheet?.open) drawQuiet(ctx);
          return;
        }
        quiet = false;
        clearNoBoard(ctx);
      }
      const showing = showsNoBoard(ctx);
      if (r?.view === "milestones" && (now.kind === "none" || now.kind === "unread")) {
        if (!showing || !sheet?.open) drawNoBoard(ctx, now);
      } else if (showing && r?.view !== "milestones") {
        clearNoBoard(ctx);
        // The sheet closes only when nothing of another is left in it.
        if (sheet?.open && !drawnIn(sheet).length) sheet.close();
      } else if (showing && now.kind === "read") {
        clearNoBoard(ctx);
      }
    };
    onReleases((r) => {
      if (pageGone(ctx)) return;
      setRel(r);
      drawMenu();
      sync();
    });
    sheet?.addEventListener("close", () => {
      // What this file said in the board's drawing goes with the board.
      clearSaid(sheet);
      // The board the tour showed, shut: it goes, and the address was never its.
      if (quiet) {
        quiet = false;
        clearNoBoard(ctx);
        return;
      }
      // A sheet shut while it shows this file's no-board, or shut empty
      // (the no-board taken away while the board is not drawn yet, or a
      // board that emptied itself before it shut), leaves the view; one
      // shut with another's drawing in it is that one's to follow.
      if (!showsNoBoard(ctx) && drawnIn(sheet).length) return;
      // The sheet held this file's drawing: it clears what it drew.
      clearNoBoard(ctx);
      if (routeNow(ctx)?.view === "milestones") go(ctx, { view: null, plan: false }, "replace");
    });
    // A board that gives way (U1 draws none for releases that do not
    // read) leaves the sheet empty: the no-board is drawn then, once a
    // task has passed and the sheet is still empty, so a board drawn again
    // in two steps (emptied, then filled) is not drawn over.
    if (sheet && w) {
      new w.MutationObserver(() => {
        if (!drawnIn(sheet).length) {
          w.setTimeout(() => {
            if (!drawnIn(sheet).length) sync();
          }, 0);
        }
      }).observe(sheet, { childList: true });
    }
    if (w) {
      const stop = followRoute(followed(ctx, w), (r) => {
        // A page that is gone has no address left to follow.
        if (pageGone(ctx)) {
          stop();
          return;
        }
        if (r.view === "milestones") void readReleases(ctx);
        sync();
      });
    }
    void followBoard(ctx);
    if (releasesNow().kind === "unknown") void firstRead(ctx);
    else sync();
  });
}
