// The release presses, the roll and the Approve dialog (U2, D10 and D13).
// A minor on next's head and a patch on current's: always there, off
// unless industry says one can be made now, with why under it. A release
// takes two presses, both the person's and each asked first: Prepare opens
// the version bump, and then the same press reads Approve, which opens the
// bump, its changelog and its UAT preview, with the press that merges it.
// Industry offers them on the board's answer (`release` of GET /releases,
// tehas-industry#1504), always: an answer without them is one that does
// not read (D24), so its presses are off and say so. The presses are drawn
// into the board's columns through the column head the board keeps
// (board.ts columnHead); the board itself is U1's. The model is the 1.x
// page's (obeya-board.model.js pressOf, approveOf, rollSays), the drawing
// the prototype's (index.html 4618-4837). This file also keeps the one
// read of the releases the top bar, the menu and the presses share.

import type { Answer, Route, ViewCtx } from "./types.js";
import { createRoot, html } from "./solid.js";
import { columnHead } from "./board.js";
import { md } from "./md.js";
import { DOWN, PLACES_UNREAD, ago } from "./text.js";
import { baseOf, routeFromLocation, writeRoute } from "./route.js";

/** What the presses say when the board's answer carries none that read. */
export const PRESSES_UNREAD = "The release presses cannot be read now.";

/** One "can" of an offer: whether, and why not. */
export interface Can {
  can: boolean;
  why: string | null;
}

/** The release roll as industry sends it on each offer (tehas-industry#1512). */
export interface Roll {
  mode: "off" | "prepare";
  state: "off" | "waiting" | "due" | "prepared";
  at: string | null;
  why: string | null;
  auto: boolean;
}

/** One release kind as industry offers it. */
export interface Offer {
  version: string | null;
  state: "none" | "prepared";
  prepare: Can;
  release: Can;
  pull: { number: number; url: string } | null;
  changes: { issue: number; title: string; kind: string }[];
  notes: string | null;
  uat: { url?: unknown; state: string } | null;
  roll?: unknown;
}

export type Kind = "minor" | "patch";

/** What Approve shows of a prepared release. */
export interface Approve {
  kind: Kind;
  title: string;
  version: string;
  pull: { number: number; url: string | null };
  groups: { label: string; lines: { n: number; title: string }[] }[];
  notes: string | null;
  uat: string | null;
  uatSays: string | null;
  can: boolean;
  why: string | null;
  rolls: boolean;
  auto: string | null;
}

/** A release press as the board draws it. */
export interface Press {
  kind: Kind;
  label: string;
  name: string;
  version: string;
  on: boolean;
  busy: boolean;
  why: string | null;
  roll: string | null;
  approve: Approve | null;
}

const rec = (x: unknown): x is Record<string, unknown> => !!x && typeof x === "object" && !Array.isArray(x);
const sn = (x: unknown): boolean => x === null || typeof x === "string";
const canOk = (c: unknown): c is Can => rec(c) && typeof c.can === "boolean" && sn(c.why) && (c.can || !!c.why);

/** Whether an offer reads whole: every key there, and a prepared one names its bump. @param {unknown} o */
export function soundOffer(o: unknown): o is Offer {
  if (!rec(o) || !(o.state === "none" || o.state === "prepared") || !canOk(o.prepare) || !canOk(o.release)) return false;
  if (!sn(o.version) || !sn(o.notes) || !Array.isArray(o.changes)) return false;
  if (!o.changes.every((c: unknown) => rec(c) && Number.isInteger(c.issue) && typeof c.title === "string" && typeof c.kind === "string")) return false;
  const pull = o.pull === null || (rec(o.pull) && Number.isInteger(o.pull.number) && typeof o.pull.url === "string");
  return pull && (o.state === "none" || !!o.pull) && (o.uat === null || (rec(o.uat) && typeof o.uat.state === "string"));
}

const ROLL_STATES = ["off", "waiting", "due", "prepared"];
/** Whether a roll reads whole; one that does not is left out, never taken as on (D13). @param {unknown} r */
export const soundRoll = (r: unknown): r is Roll =>
  rec(r) && (r.mode === "off" || r.mode === "prepare") && ROLL_STATES.includes(r.state as string) && sn(r.at) && sn(r.why)
  && (r.state === "off" || r.mode === "prepare") && (r.state !== "waiting" || !!r.why) && typeof r.auto === "boolean";

/** " 12 min ago", or nothing when the roll gives no time that reads. @param {Roll} r @param {number} at */
const rollAgo = (r: Roll, at: number): string => {
  const t = Date.parse(r.at || "");
  return Number.isNaN(t) ? "" : " " + ago(t, at);
};

/** An address the page may open: absolute http or https only. @param {unknown} u */
export const webUrl = (u: unknown): string | null => {
  try {
    return typeof u === "string" && /^https?:$/.test(new URL(u).protocol) ? u : null;
  } catch {
    return null;
  }
};

/**
 * The quiet line under a press of a factory that rolls: why it waits, that
 * it is done, or that it was prepared on its own. A why the press already
 * says under it is not said twice; a factory that does not roll says nothing.
 * @param {Offer} o @param {string | null} why @param {number} at
 */
export function rollSays(o: Offer, why: string | null, at: number): string | null {
  const r = o.roll;
  if (!soundRoll(r) || r.mode !== "prepare") return null;
  if (r.state === "waiting") return "Rolls on its own once it is done" + (r.why === why ? "." : ": " + r.why);
  if (r.state === "due" && o.state === "none") return "Done. The version bump is prepared on the next pass.";
  if (r.state === "prepared" && o.state === "prepared" && r.auto === true) return "Prepared on its own" + rollAgo(r, at) + ". Approve it to release.";
  return null;
}

const GROUPS: [string, string][] = [["feature", "Features"], ["bug", "Bugs"], ["chore", "Chores"], ["other", "Other"]];
const UAT_WORDS: Record<string, string> = {
  building: "it is being built", starting: "it is starting", pending: "it waits to start", waiting: "it waits to start",
  queued: "it waits to start", failed: "it failed to start", stopped: "it is stopped",
};

/** What the Approve dialog shows of a prepared release. @param {Offer} o @param {Kind} kind @param {string} name @param {number} at */
export function approveOf(o: Offer, kind: Kind, name: string, at: number): Approve {
  const r = o.roll;
  const auto = soundRoll(r) && r.mode === "prepare" && r.state === "prepared" && r.auto === true
    ? "The version bump was prepared on its own" + rollAgo(r, at) + ", once the release was done." : null;
  const groups = GROUPS.map(([k, label]) => ({
    label,
    lines: o.changes.filter((c) => (GROUPS.some(([g]) => g === c.kind) ? c.kind : "other") === k).map((c) => ({ n: c.issue, title: c.title })),
  })).filter((g) => g.lines.length);
  const url = o.uat ? webUrl(o.uat.url) : null, state = o.uat ? String(o.uat.state) : "";
  const pull = o.pull ?? { number: 0, url: "" };
  return {
    kind, title: "Approve " + name, version: o.version ?? "", pull: { number: pull.number, url: webUrl(pull.url) }, groups, notes: o.notes || null,
    uat: url,
    uatSays: url ? null : "The UAT preview is not up yet" + (!state ? "." : UAT_WORDS[state] ? ": " + UAT_WORDS[state] + "." : ": its state is " + state.replace(/[_-]+/g, " ") + "."),
    can: o.release.can, why: o.release.can ? null : o.release.why, rolls: kind === "minor", auto,
  };
}

/**
 * A release press on Milestones (D10): "minor" on next's head, "patch" on
 * current's. Always there; on only when it can be prepared now, or, once
 * prepared, to open what Approve shows. `rel` is the board answer's
 * `release`; one that does not read leaves the press off, saying so.
 * @param {unknown} rel @param {Kind} kind @param {boolean} busy @param {number} at
 */
export function pressOf(rel: unknown, kind: Kind, busy: boolean, at: number): Press {
  const word = kind === "minor" ? "release" : "patch", o = rec(rel) ? rel[kind] : null;
  if (!soundOffer(o)) return { kind, label: "Prepare " + word, name: word, version: "", on: false, busy: false, why: PRESSES_UNREAD, roll: null, approve: null };
  const v = o.version ? (kind === "minor" ? o.version.split(".").slice(0, 2).join(".") : o.version) : "";
  const prepared = o.state === "prepared", name = word + (v ? " " + v : "");
  const on = prepared || o.prepare.can, why = on ? null : o.prepare.why;
  return {
    kind, label: (prepared ? "Approve " : "Prepare ") + name, name, version: o.version || v, on: on && !busy, busy, why,
    roll: rollSays(o, why, at), approve: prepared ? approveOf(o, kind, name, at) : null,
  };
}

// ---- The board's answer, read once for the presses, the menu and the top bar ----

/** One ticket of a unit, as GET /releases names it. */
export interface SlotTicket {
  issue: number;
  title: string;
  stage: string;
}

/** One release of the board answer. */
export interface Slot {
  slot: string;
  title: string | null;
  version?: string;
  units: { pin: unknown; title: string; tickets: SlotTicket[] }[];
}

/** GET /releases as industry answers it (crates/obeya/src/web/api/releases.rs). */
export interface ReleasesBody {
  slots: Slot[];
  basis?: string;
  release?: unknown;
}

/** How the releases stand: not read yet, read, none planned, or unreadable. */
export type Releases =
  | { kind: "unknown" }
  | { kind: "read"; body: ReleasesBody }
  | { kind: "none"; said: string }
  | { kind: "unread"; said: string };

/** The answer of GET /releases, read: a factory that plans none is not one that cannot be read. @param {Answer} a */
export function releasesOf(a: Answer): Releases {
  const b = a.body;
  if (a.ok && rec(b) && Array.isArray(b.slots) && b.slots.every((s: unknown) => rec(s) && typeof s.slot === "string" && Array.isArray(s.units))) {
    return { kind: "read", body: b as unknown as ReleasesBody };
  }
  // Industry's own sentence for a factory that plans none (api.rs: 404, planned false).
  if (a.status === 404 && rec(b) && b.planned === false) {
    return { kind: "none", said: typeof b.error === "string" && b.error ? b.error : "This factory plans no releases." };
  }
  return { kind: "unread", said: PLACES_UNREAD };
}

let last: Releases = { kind: "unknown" };
const hearers = new Set<(r: Releases) => void>();
let reading: Promise<Releases> | null = null;
let again = false;

/**
 * Whether the page is gone: its window shut (a shut window keeps no
 * document, and its address throws when read) or its document left its
 * window. A read or a timer that lands then touches nothing of the page.
 * @param {ViewCtx} ctx
 */
export function pageGone(ctx: ViewCtx): boolean {
  const w = ctx.document.defaultView;
  return !w || !w.document;
}

/** The releases as last read. */
export const releasesNow = (): Releases => last;

/** Calls `fn` on every new read of the releases; returns the way to stop. @param {(r: Releases) => void} fn */
export function onReleases(fn: (r: Releases) => void): () => void {
  hearers.add(fn);
  return () => {
    hearers.delete(fn);
  };
}

/**
 * Reads GET /releases again and tells every hearer. An ask made while a
 * read is out is folded into one more read after it, so the last answer
 * is always one asked after the last change.
 * @param {ViewCtx} ctx
 */
export function readReleases(ctx: ViewCtx): Promise<Releases> {
  if (reading) {
    again = true;
    return reading;
  }
  reading = (async () => {
    let r: Releases;
    do {
      again = false;
      try {
        r = releasesOf(await ctx.source.get("/releases"));
      } catch {
        // An ask that throws cannot be read; the read still ends, so a press waiting on it does not stay busy.
        r = { kind: "unread", said: PLACES_UNREAD };
      }
    } while (again && !pageGone(ctx));
    last = r;
    reading = null;
    // A page shut while the read was out has no one left to tell.
    if (!pageGone(ctx)) for (const fn of [...hearers]) fn(r);
    return r;
  })();
  return reading;
}

/** Reads the releases once: the read already out, or the first. @param {ViewCtx} ctx */
export function firstRead(ctx: ViewCtx): Promise<Releases> {
  return reading ?? (last.kind === "unknown" ? readReleases(ctx) : Promise.resolve(last));
}

/** Forgets the last read and its hearers: each test page starts from nothing. */
export function forgetReleases(): void {
  last = { kind: "unknown" };
  hearers.clear();
  reading = null;
  again = false;
  busy.minor = busy.patch = false;
}

// ---- Drawing ----

/** Which kind is being pressed, so it is not pressed twice. */
const busy: Record<Kind, boolean> = { minor: false, patch: false };
const SLOT_KIND: Record<string, Kind> = { next: "minor", current: "patch" };

/** The boards drawn only to look at, kept here and not in the page, so the page has no name for them. */
const looks = new WeakSet<Element>();

/**
 * Marks a board drawn only to look at (the one the tour shows, in
 * milestones.ts): its columns get no press and ask for no read.
 * @param {Element} el
 */
export function lookOnly(el: Element): void {
  looks.add(el);
}

/** The board's columns that take presses: every one not in a board only to look at. @param {Element} sheet */
const liveCols = (sheet: Element): HTMLElement[] =>
  [...sheet.querySelectorAll<HTMLElement>(".obeya-board-col")].filter((col) => {
    for (let n: Element | null = col; n && n !== sheet; n = n.parentElement) if (looks.has(n)) return false;
    return true;
  });

/** The slot word a board column names, from its `.obeya-ms-when`. @param {Element} col */
const slotOf = (col: Element): string => col.querySelector(".obeya-ms-when")?.textContent?.trim() ?? "";

/** The press box of one release kind. @param {ViewCtx} ctx @param {Kind} kind */
export function releasePress(ctx: ViewCtx, kind: Kind): HTMLElement {
  const r = last.kind === "read" ? last.body.release : undefined;
  const p = pressOf(r, kind, busy[kind], Date.now());
  const label = p.busy ? (p.approve ? "Releasing…" : "Preparing…") : p.label;
  const b = html`<button class=${"obeya-btn obeya-rel-press" + (p.approve ? " obeya-primary" : "")} type="button">${label}</button>` as HTMLButtonElement;
  b.addEventListener("click", () => {
    if (p.approve) openRelease(ctx, p.approve);
    else askPrepare(ctx, p);
  });
  b.disabled = !p.on;
  if (p.why) b.title = p.why;
  if (p.busy) b.setAttribute("aria-busy", "true");
  const box = html`<div class="obeya-ms-release"></div>` as HTMLElement;
  box.append(b);
  if (p.why) box.append(html`<p class="obeya-ms-release-why">${p.why}</p>` as Node);
  if (p.roll) box.append(html`<p class="obeya-ms-roll">${p.roll}</p>` as Node);
  return box;
}

/**
 * Draws (or draws again) the press of every board column that takes one,
 * into the column's head (board.ts columnHead): next's and current's, the
 * backlog none. Returns whether a column had none yet, a new drawing of
 * the board.
 * @param {ViewCtx} ctx
 */
export function drawPresses(ctx: ViewCtx): boolean {
  const sheet = ctx.document.getElementById("obeya-sheet");
  if (!sheet) return false;
  let fresh = false;
  for (const col of liveCols(sheet)) {
    const kind = SLOT_KIND[slotOf(col)];
    const had = col.querySelector<HTMLElement>(".obeya-ms-release");
    if (!kind) {
      had?.remove();
      continue;
    }
    if (!had) fresh = true;
    const box = releasePress(ctx, kind);
    if (had) had.replaceWith(box);
    else columnHead(col).append(box);
  }
  return fresh;
}

/** The confirm host's question, asked first and kept open while its press runs. */
function askFirst(ctx: ViewCtx, title: string, text: string, label: string, fn: (go: HTMLButtonElement) => void): void {
  const dlg = ctx.document.getElementById("obeya-confirm") as HTMLDialogElement | null;
  if (!dlg) return;
  dlg.replaceChildren();
  const keep = html`<button class="obeya-btn" type="button">Not yet</button>` as HTMLButtonElement;
  keep.addEventListener("click", () => dlg.close());
  const go = html`<button class="obeya-btn obeya-primary" type="button">${label}</button>` as HTMLButtonElement;
  go.addEventListener("click", () => {
    if (keep.disabled) return;
    keep.disabled = true;
    fn(go);
  });
  const h = html`<h2>${title}</h2>` as HTMLElement;
  h.id = "obeya-confirm-title";
  const foot = html`<div class="obeya-confirm-foot"></div>` as HTMLElement;
  foot.append(keep, go);
  dlg.append(h, html`<p>${text}</p>` as Node, foot);
  if (!dlg.open) dlg.showModal();
  keep.focus();
}

/** A press's answer in industry's words: what it said, or why it refused. @param {Answer} a */
const saidOf = (a: Answer): string => {
  const b = a.body;
  if (rec(b) && typeof b.said === "string" && b.said) return b.said;
  if (rec(b) && typeof b.error === "string" && b.error) return b.error;
  return DOWN;
};

/**
 * Sends one release press (POST /releases/prepare or /releases/release,
 * body {kind}). The question stays, and Escape does not take it away,
 * until industry answers (an ask that throws is an answer that refused).
 * The press is busy on the board and in the question, and so is Approve
 * under it, until then and until the releases are read again after it.
 * @param {ViewCtx} ctx @param {HTMLButtonElement} go @param {string} busyLabel
 * @param {"prepare" | "release"} step @param {Kind} kind @param {() => void} [done] @param {HTMLButtonElement} [under]
 */
async function pressRelease(ctx: ViewCtx, go: HTMLButtonElement, busyLabel: string, step: "prepare" | "release", kind: Kind, done?: () => void, under?: HTMLButtonElement): Promise<void> {
  const dlg = ctx.document.getElementById("obeya-confirm") as HTMLDialogElement | null;
  busy[kind] = true;
  drawPresses(ctx);
  go.disabled = true;
  go.setAttribute("aria-busy", "true");
  go.textContent = busyLabel;
  if (under) {
    under.disabled = true;
    under.setAttribute("aria-busy", "true");
    under.textContent = busyLabel;
  }
  // Escape is held only while the question is this press's own.
  const hold = (e: Event): void => {
    if (dlg?.contains(go)) e.preventDefault();
  };
  dlg?.addEventListener("cancel", hold);
  let a: Answer;
  try {
    a = await ctx.source.request("POST", "/releases/" + step, JSON.stringify({ kind }));
  } catch {
    a = { ok: false, status: 0, body: null };
  } finally {
    dlg?.removeEventListener("cancel", hold);
  }
  // The page shut while industry answered: nothing of it is drawn or read again.
  if (pageGone(ctx)) {
    busy[kind] = false;
    return;
  }
  const ok = a.ok && !(rec(a.body) && a.body.ok === false);
  // Only its own question: one drawn there since is someone else's.
  if (dlg?.contains(go)) dlg.close();
  if (ok && done) done();
  ctx.toast(saidOf(a));
  // The press stays busy until the releases are read again: the last read
  // is the offer before this press, and drawn from it the press would come
  // back on and could be sent twice.
  try {
    await readReleases(ctx);
  } finally {
    busy[kind] = false;
    if (under && !ok) {
      under.disabled = false;
      under.removeAttribute("aria-busy");
      under.textContent = "Approve";
    }
    drawPresses(ctx);
  }
}

/** Prepare, asked first. @param {ViewCtx} ctx @param {Press} p */
function askPrepare(ctx: ViewCtx, p: Press): void {
  askFirst(ctx, "Prepare " + p.name + "?", "This opens a version bump for " + p.version + ". Nothing is released until you approve it.", "Prepare " + p.name,
    (go) => void pressRelease(ctx, go, "Preparing…", "prepare", p.kind));
}

/**
 * Leaves the sheet for a ticket's chat, the board kept in history (the
 * prototype's leaveSheet): the sheet closes without a write of its own,
 * then the chat's address is pushed.
 * @param {ViewCtx} ctx @param {number} n
 */
function leaveFor(ctx: ViewCtx, n: number): void {
  const d = ctx.document, w = d.defaultView;
  if (pageGone(ctx)) return;
  const sheet = d.getElementById("obeya-sheet") as HTMLDialogElement | null;
  if (sheet?.open) sheet.close();
  if (!w) return;
  const base = baseOf(d);
  const r: Route = { ...routeFromLocation(w.location, base), chat: { n }, view: null, plan: false, list: null, q: "", m: null };
  writeRoute(w.history, w.location, r, "push", base);
}

/**
 * The UAT preview: in the preview dialog U4's preview.ts promises
 * (`openPreview(ctx, url, n)`) once it is there, else in a dialog of this
 * file's own, drawn as the prototype's openPreview draws it.
 * @param {ViewCtx} ctx @param {string} url
 */
async function openUat(ctx: ViewCtx, url: string): Promise<void> {
  try {
    const m = (await import("./preview.js")) as Record<string, unknown>;
    if (typeof m.openPreview === "function") {
      (m.openPreview as (c: ViewCtx, u: string, n?: number) => void)(ctx, url);
      return;
    }
  } catch {
    /* the preview part did not load: this file's own dialog below */
  }
  const d = ctx.document;
  let host = url;
  try {
    host = new URL(url).host;
  } catch {
    return;
  }
  const dlg = html`<dialog class="obeya-sheet obeya-wide obeya-preview" aria-labelledby="obeya-preview-title"></dialog>` as HTMLDialogElement;
  const h2 = html`<h2>Preview</h2>` as HTMLElement;
  h2.id = "obeya-preview-title";
  const full = html`<a class="obeya-btn obeya-primary" target="_blank" rel="noopener noreferrer">Open in a full window</a>` as HTMLAnchorElement;
  full.href = url;
  const close = html`<button class="obeya-close" type="button" aria-label="Close">${"×"}</button>` as HTMLButtonElement;
  close.addEventListener("click", () => dlg.close());
  const hd = html`<div><div class="obeya-sheet-meta">${host}</div></div>` as HTMLElement;
  hd.prepend(h2);
  const head = html`<div class="obeya-sheet-head"></div>` as HTMLElement;
  head.append(hd, full, close);
  const frame = d.createElement("iframe");
  frame.className = "obeya-pv-frame";
  frame.setAttribute("sandbox", "allow-scripts allow-forms allow-same-origin");
  frame.setAttribute("referrerpolicy", "no-referrer");
  frame.title = "Preview";
  frame.setAttribute("src", url);
  const stage = html`<div class="obeya-pv-stage"></div>` as HTMLElement;
  stage.append(frame);
  dlg.append(head, stage);
  dlg.addEventListener("close", () => dlg.remove());
  d.body.append(dlg);
  dlg.showModal();
}

/** The Approve dialog of a prepared release (#obeya-release). @param {ViewCtx} ctx @param {Approve} x */
export function openRelease(ctx: ViewCtx, x: Approve): void {
  const dlg = ctx.document.getElementById("obeya-release") as HTMLDialogElement | null;
  if (!dlg) return;
  const h = html`<h2>${x.title}</h2>` as HTMLElement;
  h.id = "obeya-release-title";
  const what = html`<p class="obeya-confirm-what">${"Version " + x.version}</p>` as HTMLElement;
  if (x.pull.url) {
    const a = html`<a class="obeya-rel-pull" target="_blank" rel="noopener noreferrer">${"Open the version bump #" + x.pull.number}</a>` as HTMLAnchorElement;
    a.href = x.pull.url;
    what.append(" · ", a);
  }
  const log = html`<section class="obeya-rel-log" aria-label="Changelog"><h3>Changelog</h3></section>` as HTMLElement;
  if (!x.groups.length) log.append(html`<p class="obeya-off">No change is listed for it.</p>` as Node);
  for (const g of x.groups) {
    const ul = html`<ul></ul>` as HTMLElement;
    for (const c of g.lines) {
      const b = html`<button class="obeya-rel-line" type="button"><span class="obeya-id">${"#" + c.n}</span>${" " + c.title}</button>` as HTMLButtonElement;
      b.addEventListener("click", () => {
        dlg.close();
        leaveFor(ctx, c.n);
      });
      const li = ctx.document.createElement("li");
      li.append(b);
      ul.append(li);
    }
    log.append(html`<h4>${g.label}</h4>` as Node, ul);
  }
  if (x.notes) {
    const notes = html`<div class="obeya-rel-notes obeya-md"></div>` as HTMLElement;
    notes.innerHTML = md(x.notes);
    log.append(notes);
  }
  const uat = html`<div class="obeya-rel-uat"></div>` as HTMLElement;
  if (x.uat) {
    const url = x.uat;
    const open = html`<button class="obeya-btn" type="button">Open UAT</button>` as HTMLButtonElement;
    open.addEventListener("click", () => void openUat(ctx, url));
    const full = html`<a class="obeya-btn" target="_blank" rel="noopener noreferrer">Open in a full window</a>` as HTMLAnchorElement;
    full.href = url;
    uat.append(open, full);
  } else uat.append(html`<p class="obeya-off">${x.uatSays}</p>` as Node);
  const close = html`<button class="obeya-btn" type="button">Close</button>` as HTMLButtonElement;
  close.addEventListener("click", () => dlg.close());
  const go = html`<button class="obeya-btn obeya-primary" type="button">Approve</button>` as HTMLButtonElement;
  go.disabled = !x.can;
  if (x.why) go.title = x.why;
  go.addEventListener("click", () =>
    askFirst(ctx, "Release " + x.version + "?", "This merges the version bump as you. " + (x.rolls ? "The release is tagged and the milestones roll." : "The release is tagged."),
      "Release " + x.version, (b) => void pressRelease(ctx, b, "Releasing…", "release", x.kind, () => dlg.close(), go)));
  const foot = html`<div class="obeya-confirm-foot"></div>` as HTMLElement;
  foot.append(close, go);
  dlg.replaceChildren(h, what, ...(x.auto ? [html`<p class="obeya-rel-auto">${x.auto}</p>` as Node] : []), log, uat,
    ...(x.why ? [html`<p class="obeya-rel-why">${x.why}</p>` as Node] : []), foot);
  if (!dlg.open) dlg.showModal();
}

/** Whether a change is this file's own drawing of a press, and nothing of the board's. @param {MutationRecord} m */
function ours(m: MutationRecord): boolean {
  const own = (n: Node | null): boolean => !!n && n.nodeType === 1 && !!(n as Element).closest?.(".obeya-ms-release");
  if (own(m.target)) return true;
  const nodes = [...m.addedNodes, ...m.removedNodes];
  return nodes.length > 0 && nodes.every((n) => n.nodeType === 1 && (n as Element).classList.contains("obeya-ms-release"));
}

/**
 * What the board's columns say, the presses left out: each column's text
 * and the tickets in it (their `data-obeya-n`). Two drawings that say the
 * same are one board to the presses, however far apart they come.
 * @param {Element} sheet
 */
function boardSays(sheet: Element): string {
  const d = sheet.ownerDocument, w = d.defaultView;
  return liveCols(sheet).map((col) => {
    const text: string[] = [];
    if (w) {
      const walk = d.createTreeWalker(col, w.NodeFilter.SHOW_TEXT);
      for (let n = walk.nextNode(); n; n = walk.nextNode()) {
        if (!n.parentElement?.closest(".obeya-ms-release")) text.push(n.nodeValue ?? "");
      }
    }
    const ns = [...col.querySelectorAll("[data-obeya-n]")].map((c) => c.getAttribute("data-obeya-n"));
    return JSON.stringify([slotOf(col), ns, text.join("")]);
  }).join("\n");
}

/**
 * Mounts the presses: they follow the board. Each drawing of the board's
 * columns (U1's drawing in #obeya-sheet) gets its presses at once, from
 * the last read. A board only to look at (marked by lookOnly, the one the
 * tour shows) gets none and asks for no read. A drawing that says what
 * no drawing has said since the sheet opened (a ticket moved, a stage changed, the board drawn for the
 * first time) reads the releases again, so they say what industry says
 * now; each answer draws them again. Each thing the board says asks once
 * while the sheet stays open, whatever the answers say: the answers never
 * start the count again, so a board drawn again on the answers, in any
 * number of steps, at any delay and with answers that keep changing, asks
 * at most once for each drawing it has not drawn before, and the two
 * never loop. Only the sheet shutting starts the count again. A page that
 * shuts asks for nothing more: a timer or a read still out then lands on
 * no one, and a page already shut when they mount gets no presses.
 * @param {ViewCtx} ctx
 */
export function mountReleases(ctx: ViewCtx): void {
  // A page shut before the presses mount gets none, and asks for nothing.
  if (pageGone(ctx)) return;
  createRoot(() => {
    const sheet = ctx.document.getElementById("obeya-sheet");
    const w = ctx.document.defaultView;
    if (!sheet || !w) return;
    let timer: ReturnType<typeof setTimeout> | null = null;
    // What the columns have said since the sheet opened, each asked for once.
    let said = new Set<string>();
    // The sheet shut, even when it is opened again in the same task: a
    // record that had the attribute and is followed by none.
    const shut = new w.MutationObserver((records) => {
      const gone = records.some((m, i) => m.oldValue !== null && (i + 1 < records.length ? records[i + 1]!.oldValue === null : !sheet.hasAttribute("open")));
      if (gone) said = new Set();
    });
    shut.observe(sheet, { attributes: true, attributeFilter: ["open"], attributeOldValue: true });
    const watch = new w.MutationObserver((records) => {
      if (records.every(ours) || !liveCols(sheet).length) return;
      const fresh = drawPresses(ctx);
      watch.takeRecords();
      const says = boardSays(sheet);
      if (said.has(says)) return;
      said.add(says);
      if (timer) clearTimeout(timer);
      timer = setTimeout(() => {
        timer = null;
        // A page shut since the board was drawn asks for nothing.
        if (!pageGone(ctx)) void readReleases(ctx);
      }, fresh ? 0 : 150);
    });
    watch.observe(sheet, { childList: true, subtree: true });
    onReleases(() => {
      drawPresses(ctx);
      watch.takeRecords();
    });
    void firstRead(ctx);
  });
}
