// The Tasks and Pins menus and the dock (U3), and the host of the one
// menu region the top bar shares (#obeya-mega). Three buttons open it:
// Tasks and Pins are drawn here, Milestones is U2's (milestones.ts),
// which says at its mount how it draws, megaDrawer("milestones", draw),
// and calls openMega("milestones") and closeMega() from here.
// The host keeps aria-expanded on the three buttons, `hidden` on the
// region and the scrim, as the prototype's openMega/drawMega do. The
// dock is the band a person anchors Tasks or Milestones in, under the
// bar, kept in their own store on the server (PUT /anchors).
import type { ViewCtx } from "./types.js";
import { createRoot, html, insert } from "./solid.js";
import { DOWN, short } from "./text.js";
import {
  PINS_MAX, STAGES, bump, chatId, chatKind, chatState, chatTitle, go, inner, needReleases, needState, needTickets, onPress, openList,
  pinIcon, said, skeleton, stageKey, stageNameOf, togglePin, world, worldTick, type Slot,
} from "./side.js";

/** The three menus the region holds, one at a time. */
export type MegaKind = "tasks" | "milestones" | "pins";
/** What fills the emptied region; it may hand back how to stop drawing. */
export type MegaDraw = (box: HTMLElement) => void | (() => void);

const BUTTONS: Record<MegaKind, string> = { tasks: "obeya-tasks-btn", milestones: "obeya-milestones", pins: "obeya-pins-btn" };
/** The menus by the names their buttons wear, for the region and the line a missing one says. */
const LABELS: Record<MegaKind, string> = { tasks: "Tasks", milestones: "Milestones", pins: "Pinned chats" };
/** Whether a name a caller passes is one of the three menus, not a key any object has. */
const isMenu = (which: unknown): which is MegaKind => typeof which === "string" && Object.prototype.hasOwnProperty.call(BUTTONS, which);

let doc: Document | null = null;
let open: MegaKind | null = null;
let stop: (() => void) | null = null;
/** The menu open now that says its part is not there, or null. */
let lacking: MegaKind | null = null;
const drawers: Partial<Record<MegaKind, MegaDraw>> = Object.create(null);

function theDoc(): Document | null {
  return doc ?? (typeof document === "undefined" ? null : document);
}

/** Says which menu is open on the buttons, the region and the scrim. */
function mark(d: Document): void {
  for (const k of Object.keys(BUTTONS) as MegaKind[]) {
    d.getElementById(BUTTONS[k])?.setAttribute("aria-expanded", String(open === k));
  }
  const box = d.getElementById("obeya-mega");
  const scrim = d.getElementById("obeya-scrim");
  if (box) box.hidden = !open;
  if (scrim) scrim.hidden = !open;
}

/** Stops the drawing of the menu that was open and empties the region. */
function empty(d: Document): void {
  if (stop) stop();
  stop = null;
  lacking = null;
  d.getElementById("obeya-mega")?.replaceChildren();
}

/** The menu open now, or null. */
export function megaOpen(): MegaKind | null {
  return open;
}

/**
 * Opens one menu in the shared region, or closes it when that menu is
 * already open (the prototype's toggle). `draw` fills the emptied region;
 * without it the menu's own drawer (registered by its mount) is used.
 */
export function openMega(which: MegaKind, draw?: MegaDraw): void {
  const d = theDoc();
  if (!d || !isMenu(which)) return;
  if (draw) drawers[which] = draw;
  if (open === which) {
    closeMega();
    return;
  }
  empty(d);
  open = which;
  mark(d);
  const box = d.getElementById("obeya-mega");
  if (!box) return;
  box.setAttribute("aria-label", LABELS[which]);
  const top = d.getElementById("obeya-tasks-btn")?.closest("header");
  if (top) box.style.top = top.getBoundingClientRect().bottom + 10 + "px";
  const fill = drawers[which];
  const done = fill ? fill(box) : undefined;
  stop = typeof done === "function" ? done : null;
}

/** Closes the open menu, if any, and hands the focus back to its button. */
export function closeMega(): void {
  const d = theDoc();
  if (!d || !open) return;
  const was = open;
  open = null;
  empty(d);
  mark(d);
  (d.getElementById(BUTTONS[was]) as HTMLElement | null)?.focus();
}

/** What the region says for a menu whose part has not said how it draws. */
const missing = (which: MegaKind) => (box: HTMLElement) => {
  box.append(html`<p class="obeya-empty">${"The " + LABELS[which] + " menu is not there."}</p>` as Node);
  lacking = which;
};

/**
 * The tour's quiet hook, found by its name: shows the menu it names, or
 * closes the region with null, and never toggles or writes the address.
 * A menu whose part has not said how it draws opens saying so, never a
 * silent nothing.
 */
export function showMega(which: MegaKind | null): void {
  const d = theDoc();
  if (!d || (which !== null && !isMenu(which))) return;
  if (which === null) {
    if (!open) return;
    open = null;
    empty(d);
    mark(d);
    return;
  }
  if (open === which) {
    // The open menu is drawn again only when it said it was not there
    // and its part has since said how it draws.
    if (!(lacking === which && drawers[which])) return;
    empty(d);
    open = null;
  }
  if (drawers[which]) openMega(which);
  else {
    openMega(which, missing(which));
    delete drawers[which];
  }
}

/** Lets a menu's mount register how it draws, so openMega(which) alone works. */
export function megaDrawer(which: MegaKind, draw: MegaDraw): void {
  drawers[which] = draw;
}

/** Draws into the region reactively until the menu closes. */
function reactive(box: HTMLElement, fn: () => unknown): () => void {
  return createRoot((dispose) => {
    insert(box, fn);
    return dispose;
  });
}

// ---- Shared parts of a menu ----

const ABOUT: Record<string, string> = { idea: "Not in line yet", queue: "Waiting for a free lane", plan: "A blueprint is being drawn", build: "Being built right now", review: "Waiting for a person to merge", stop: "Paused, needs a look", ship: "Finished in this release", other: "A stage of this factory's own" };
/** How many rows a menu's column shows before its "View all". */
const ROWS = 3;

/** A menu's head: its title, a line under it, and its actions. */
export function megaHead(title: string, sub: string, actions: unknown[]): Element {
  return html`<div class="obeya-mega-head"><div><h2>${title}</h2><p>${sub}</p></div><div class="obeya-mega-actions">${actions}</div></div>`;
}

/** A menu's button: it closes the menu, then acts. */
export function megaButton(text: string, fn: () => void, primary = false): Element {
  return onPress(html`<button class=${"obeya-btn" + (primary ? " obeya-primary" : "")} type="button">${text}</button>` as Element, (e) => {
    e.stopPropagation();
    closeMega();
    fn();
  });
}

const anchorIcon = (): Element =>
  html`<svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="3.5" r="1.6" stroke="currentColor" stroke-width="1.4" fill="none"/><path d="M8 5.1V14M5 8h6M2.8 10.2c.6 2.2 2.7 3.8 5.2 3.8s4.6-1.6 5.2-3.8" stroke="currentColor" stroke-width="1.4" fill="none" stroke-linecap="round"/></svg>`;

let mctx: ViewCtx | null = null;

/** Keeps Tasks or Milestones open under the bar, or stops; the server keeps the choice. */
export async function setAnchor(which: "tasks" | "milestones", on: boolean): Promise<void> {
  const ctx = mctx;
  if (!ctx) return;
  const want = { ...world.anchors, [which]: on };
  const a = await ctx.source.request("PUT", "/anchors", JSON.stringify(want));
  if (!a.ok) {
    ctx.toast(said(a, DOWN));
    return;
  }
  world.anchors = want;
  bump();
  ctx.toast(on ? (which === "tasks" ? "Tasks" : "Milestones") + " stays open under the bar for you." : "Unanchored.");
}

/** The anchor button a menu's head carries (U2's Milestones may use it too). */
export function anchorButton(which: "tasks" | "milestones"): Element {
  const on = world.anchors[which];
  const b = html`<button class=${"obeya-btn obeya-anchor" + (on ? " obeya-on" : "")} type="button" aria-pressed=${String(on)}
    title=${on ? "Stop keeping it open under the bar" : "Keep it open under the bar, just for you"}>${anchorIcon()}${on ? "Anchored" : "Anchor under the bar"}</button>` as Element;
  return onPress(b, (e) => {
    e.stopPropagation();
    void setAnchor(which, !on);
  });
}

/** The stages Tasks shows: Other only while a ticket is in a stage Obeya does not know (D28). */
export const stagesShown = (): [string, string][] =>
  STAGES.concat(world.list.some((t) => stageKey(t) === "other") ? [["other", "Other"]] : []);
const inStage = (k: string): typeof world.list => world.list.filter((t) => stageKey(t) === k);

/** The thin bar in the stage colours. */
function miniBar(segs: [string, number][], cls = ""): Element {
  return html`<span class=${"obeya-mini" + (cls ? " " + cls : "")} aria-hidden="true">${segs.filter(([, n]) => n).map(([c, n]) => {
    const i = html`<i class=${c}></i>` as HTMLElement;
    i.style.flex = String(n);
    return i;
  })}</span>`;
}

// ---- Tasks ----

function drawTasks(d: Document): unknown {
  worldTick();
  if (world.state === "down" || world.tickets === "down" || (world.state === "ready" && !world.readable)) return html`<p class="obeya-col-none">${DOWN}</p>`;
  if (world.tickets !== "ready" || world.state !== "ready") {
    return [skeleton(1, "obeya-head-skel"), html`<div class="obeya-mega-grid obeya-cols-7">${Array.from({ length: 7 }, () => html`<div class="obeya-mega-col">${skeleton(4)}</div>`)}</div>`];
  }
  const open = world.list.filter((t) => t.stage !== "ship").length;
  const next = world.slots.find((x) => x.slot === "next");
  const toward = next && next.title ? ", toward " + next.title : "";
  const cols = stagesShown().map(([k, name]) => {
    const here = inStage(k);
    const rows = here.slice(0, ROWS).map((t) => {
      const r = html`<button class="obeya-mega-row" type="button" title=${t.title}><span class="obeya-id">#${t.n}</span><span class="obeya-t">${t.title}</span>${k === "other"
        ? html`<span class="obeya-m">${stageNameOf(t)}</span>`
        : null}</button>` as Element;
      return onPress(r, () => {
        closeMega();
        go(d, { chat: { n: t.n } });
      });
    });
    const all = here.length > ROWS
      ? onPress(html`<button class="obeya-col-all" type="button">View all ${here.length}</button>` as Element, (e) => {
          e.stopPropagation();
          closeMega();
          openList(d, { kind: "stage", stage: k });
        })
      : null;
    return html`<section class=${"obeya-mega-col obeya-s-" + k}><div class="obeya-col-head"><span class="obeya-dot"></span><b>${name}</b><span class="obeya-col-n">${String(here.length)}</span></div><p class="obeya-col-about">${ABOUT[k] ?? ""}</p>${here.length
      ? null
      : html`<p class="obeya-col-none">Nothing here right now.</p>`}${rows}${all}</section>`;
  });
  return [
    megaHead("Tasks", open + " open tickets" + toward + ". Pick one to talk about it.", [anchorButton("tasks"), megaButton("View all tasks", () => openList(d, { kind: "tasks" }))]),
    html`<div class="obeya-mega-grid obeya-cols-7">${cols}</div>`,
  ];
}

// ---- Pinned chats ----

function drawPins(ctx: ViewCtx): unknown {
  worldTick();
  const d = ctx.document;
  if (world.state === "down") return html`<p class="obeya-col-none">${DOWN}</p>`;
  if (world.state !== "ready") return [skeleton(1, "obeya-head-skel"), html`<div class="obeya-mega-grid obeya-cols-cards">${Array.from({ length: 3 }, () => html`<div class="obeya-mega-col">${skeleton(4)}</div>`)}</div>`];
  const now = Date.now();
  const pinned = world.pins.map((cid) => world.chats.find((c) => c.cid === cid)).filter((c): c is NonNullable<typeof c> => !!c);
  const head = megaHead("Pinned chats", pinned.length + " of " + PINS_MAX + " pinned. Pin a chat from its header or its row in the side.", [megaButton("View all chats", () => openList(d, { kind: "chats" }))]);
  if (!pinned.length) return [head, html`<p class="obeya-col-none">Nothing pinned yet.</p>`];
  const cards = pinned.map((c) => {
    const [kind, cls] = chatKind(c);
    const card = html`<button class=${"obeya-pin-card " + cls + (c.unread ? " obeya-unread" : "")} type="button" aria-current=${String(c.cid === world.cur.cid)}><div class="obeya-pc-top">${chatId(c)}<span class=${"obeya-tag " + cls}>${kind}</span><span class="obeya-pc-when">${c.unread ? "New: " + c.unread : short(c.at, now)}</span></div><b class="obeya-pc-title">${c.title || "New chat"}</b><p class="obeya-pc-last">${chatState(c)}</p>${inner("obeya-unpin", "Unpin " + chatTitle(c), () => void togglePin(ctx, c), "×", "Unpin")}</button>` as Element;
    return onPress(card, () => {
      closeMega();
      go(d, { chat: { cid: c.cid } });
    });
  });
  return [head, html`<div class="obeya-mega-grid obeya-cols-cards">${cards}</div>`];
}

// ---- The top bar's buttons ----

function tasksButton(b: HTMLElement): void {
  insert(b, () => {
    worldTick();
    const ready = world.tickets === "ready";
    const counts = STAGES.map(([k]) => inStage(k).length);
    const open = ready ? world.list.filter((t) => t.stage !== "ship").length : 0;
    return [
      html`<span class="obeya-nl">Tasks</span>`,
      ready ? miniBar(STAGES.map(([k], i) => ["obeya-s-" + k, counts[i] ?? 0])) : null,
      ready ? html`<span class="obeya-total">${String(open)}</span>` : null,
      html`<span class="obeya-caret">▾</span>`,
    ];
  });
}

function pinsButton(b: HTMLElement): void {
  insert(b, () => {
    worldTick();
    const n = world.pins.filter((cid) => world.chats.some((c) => c.cid === cid)).length;
    const news = world.chats.some((c) => world.pins.includes(c.cid) && !!c.unread);
    b.classList.toggle("obeya-news", news);
    b.setAttribute("aria-label", "Pinned chats, " + n + (news ? ", with news" : ""));
    return [pinIcon(), html`<span class="obeya-nl">Pinned chats</span>`, html`<span class="obeya-total">${String(n)}</span>`, html`<span class="obeya-caret">▾</span>`];
  });
}

// ---- The dock ----

/** The tickets of a release, from its units. */
const inRelease = (x: Slot): number[] => (x.units ?? []).flatMap((u) => (u.tickets ?? []).map((t) => t.issue));
/** A release's split: finished, in progress, in line, waiting on someone. */
function releaseSegs(ns: number[]): [string, number, string][] {
  const st = (n: number): string | null => world.list.find((t) => t.n === n)?.stage ?? null;
  const by = (ks: string[]): number => ns.filter((n) => ks.includes(st(n) ?? "")).length;
  return [["obeya-s-ship", by(["ship"]), "finished"], ["obeya-s-build", by(["plan", "build", "review"]), "in progress"], ["obeya-s-queue", by(["queue", "idea"]), "in line"], ["obeya-s-stop", by(["stop"]), "waiting on someone"]];
}

function drawDock(d: Document, dock: HTMLElement): unknown {
  worldTick();
  const a = world.anchors;
  dock.hidden = !a.tasks && !a.milestones;
  if (dock.hidden) return null;
  if (!world.readable || world.tickets === "down") return html`<p class="obeya-dock-row">${DOWN}</p>`;
  const lead = (which: "tasks" | "milestones", label: string): Element => {
    const un = onPress(html`<button class="obeya-dock-anchor" type="button" title=${"Unanchor " + label} aria-label=${"Unanchor " + label}>${anchorIcon()}</button>` as Element, () => void setAnchor(which, false));
    const name = onPress(html`<button class="obeya-dock-name" type="button">${label}</button>` as Element, (e) => {
      e.stopPropagation();
      // A menu no mount has said how to draw goes to its top bar button,
      // whose own part opens it; the region never opens empty.
      if (drawers[which]) openMega(which);
      else (d.getElementById(BUTTONS[which]) as HTMLElement | null)?.click();
    });
    return html`<div class="obeya-dock-lead">${un}${name}</div>`;
  };
  const rows: unknown[] = [];
  if (a.tasks) {
    // Counts of tickets not yet read would say nothing is there: placeholders until they are.
    const pills = world.tickets !== "ready" ? skeleton(1) : stagesShown().map(([k, name], i) => {
      const n = inStage(k).length;
      const b = html`<button class=${"obeya-stage obeya-s-" + k} type="button" data-obeya-name=${name} aria-label=${name + ", " + n}><span class="obeya-dot"></span><span class="obeya-lbl">${name}</span><b>${String(n)}</b></button>` as Element;
      return [i ? html`<span class="obeya-join"></span>` : null, onPress(b, () => openList(d, { kind: "stage", stage: k }))];
    });
    rows.push(html`<div class="obeya-dock-row">${lead("tasks", "Tasks")}<div class="obeya-dock-items">${pills}</div></div>`);
  }
  if (a.milestones) {
    const items = world.releases === "down"
      ? html`<span class="obeya-dock-rel">${world.releasesSaid}</span>`
      : world.slots.map((x) => {
          const ns = inRelease(x), segs = releaseSegs(ns), title = x.title || "";
          const b = html`<button class="obeya-dock-rel" type="button" title=${title + ": " + segs.map(([, n, w]) => n + " " + w).join(", ")}><b>${title}</b>${miniBar(segs.map(([c, n]) => [c, n]))}<span>${(segs[0]?.[1] ?? 0) + "/" + ns.length}</span></button>` as Element;
          return onPress(b, () => openList(d, { kind: "release", release: x.slot }));
        });
    rows.push(html`<div class="obeya-dock-row">${lead("milestones", "Milestones")}<div class="obeya-dock-items">${items}</div></div>`);
  }
  return rows;
}

export function mountMega(ctx: ViewCtx): void {
  const d = ctx.document;
  doc = d;
  mctx = ctx;
  if (!ctx.source) return;
  void needState(ctx);
  void needTickets(ctx);
  megaDrawer("tasks", (box) => {
    void needReleases(ctx);
    return reactive(box, () => drawTasks(d));
  });
  megaDrawer("pins", (box) => reactive(box, () => drawPins(ctx)));
  const tasks = d.getElementById("obeya-tasks-btn");
  const pins = d.getElementById("obeya-pins-btn");
  const dock = d.getElementById("obeya-dock");
  createRoot(() => {
    if (tasks) tasksButton(tasks);
    if (pins) pinsButton(pins);
    if (dock) {
      insert(dock, () => {
        if (world.anchors.milestones) void needReleases(ctx);
        return drawDock(d, dock);
      });
    }
  });
  tasks?.addEventListener("click", (e: Event) => {
    e.stopPropagation();
    openMega("tasks");
  });
  pins?.addEventListener("click", (e: Event) => {
    e.stopPropagation();
    openMega("pins");
  });
  d.getElementById("obeya-scrim")?.addEventListener("click", closeMega);
  d.addEventListener("keydown", (e: Event) => {
    if ((e as KeyboardEvent).key === "Escape" && open && !d.querySelector("dialog[open]")) closeMega();
  });
}
