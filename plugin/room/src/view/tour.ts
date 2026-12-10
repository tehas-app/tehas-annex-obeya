// The tour, the page's own documentation (D4) (U8): a part of the tour per
// part of the page, each of a few steps that point at an area and say what
// it is for (the prototype's TOUR, startTour, tourShow, drawTour and
// placeTour). It opens once, on a person's first sign-in, and again from
// the account menu. It shows the real menus and views quietly: the tour
// never writes the address, and what it opened it closes again. The menus
// and the Milestones view are other parts' to draw: the tour asks them
// through the quiet show hooks their files export (showMega, showBoard,
// showSide), or through tourShows, and shows nothing of a part whose hook
// is not there yet.
import type { ViewCtx } from "./types.js";
import { createRoot } from "./solid.js";
import { accountMenuOpen, showAccountMenu } from "./account.js";
import { baseOf, routeFromLocation } from "./route.js";

/** The prototype's LAG.short: a first sign-in's tour opens this long after the page. */
export const LAG_SHORT = 450;

/** What a step shows first: a menu, the Milestones view, the account menu. */
interface Show {
  mega?: "tasks" | "milestones" | "pins";
  board?: boolean;
  menu?: boolean;
}

interface Step {
  at?: string[];
  show?: Show;
  title: string;
  text: string;
}

interface Part {
  key: string;
  name: string;
  side?: boolean;
  steps: Step[];
}

/** The quiet show hooks of the parts the tour opens, none writing the address. */
export interface ShowHooks {
  showMega(which: "tasks" | "milestones" | "pins" | null): void;
  showBoard(on: boolean): void;
  showSide(on: boolean): void;
}

export const TOUR: Part[] = [
  { key: "start", name: "Obeya", steps: [
    { title: "A tour of Obeya", text: "Obeya is the factory's big room. Here you see how the work stands, talk it through with your helper, and decide where it goes. The tour shows each part of the page in turn. It changes nothing, and you can leave it at any point or pick a part above." },
  ] },
  { key: "chats", name: "Chats", steps: [
    { at: [".obeya-chat"], title: "Your chat with the helper", text: "Each chat is between you and your helper, and no one else reads it. Ask how a ticket stands, describe an idea or a problem, or think a plan through. Work goes on while you are in another chat." },
    { at: ["#obeya-compose"], title: "Writing a message", text: "Type # to name a ticket or one of your chats, and / for a command. Images and files can go with a message. Nothing is filed or changed until you press for it." },
    { at: [".obeya-acts-panel", "#obeya-compose"], title: "Here are the actions you can take", text: "In a chat about a ticket or an epic, its actions sit in one row under the box, the safe ones first: prioritize, hold, ask for a blueprint, move to the front, choose its release, open a preview, answer, approve or try again, and last, close it as done, not planned or a duplicate. Those that do not fit are under More actions. The chat's head opens the whole ticket, and the logbook beside it shows the issue's history." },
  ] },
  { key: "side", name: "Your list", side: true, steps: [
    { at: ["#obeya-needs"], title: "What needs you", text: "Tickets waiting on your answer or your approval, and chats you left with a choice open." },
    { at: [".obeya-panes"], title: "Your chats and tickets", text: "Chats are your conversations, the latest first. Tickets are the ones you opened lately. New chat, at the top, starts another." },
  ] },
  { key: "tasks", name: "Tasks", steps: [
    { at: ["#obeya-mega"], show: { mega: "tasks" }, title: "The work by stage", text: "Tasks shows every open ticket by its stage, from queued to merged. Pick one to talk about it, or view them all in a list you can sort and filter. Anchor the menu to keep it under the top bar." },
  ] },
  { key: "milestones", name: "Milestones", steps: [
    { at: ["#obeya-mega"], show: { mega: "milestones" }, title: "The releases", text: "Every ticket is in one of three releases: current, the release out now, which takes patches; next, which the factory works toward; and the backlog, which new tickets join." },
    { at: [".obeya-board-cols"], show: { board: true }, title: "The Milestones view", text: "Each release is a column, and the order in a column is the order the factory works in." },
    { at: [".obeya-board-col:nth-child(2) .obeya-board-list"], show: { board: true }, title: "Prioritizing", text: "Drag a ticket up or down to change its place, or use the arrows on its card. An epic's tickets sit together and move as one. A ticket being blueprinted or built moves too, and its work goes on." },
    { at: [".obeya-board-col:nth-child(3)"], show: { board: true }, title: "Setting releases", text: "Drag a ticket into another release, or choose the release on its card. An epic ships as one, so moving one of its tickets moves the whole epic." },
    { at: [".obeya-auto"], show: { board: true }, title: "Auto release", text: "Auto release proposes a plan for the next release: urgent tickets first, then the rest in their order, up to ten. Nothing moves until you apply it." },
  ] },
  { key: "pins", name: "Pinned chats", steps: [
    { at: ["#obeya-mega"], show: { mega: "pins" }, title: "Here you find your pinned chats", text: "Pin a chat from its head, up to five, and it waits here." },
  ] },
  { key: "search", name: "Search", steps: [
    { at: ["#obeya-search", "#obeya-search-toggle"], title: "Search", text: "Search finds your own chats first, then the factory's tickets, by their words or by what they mean. It never shows anyone else's chats." },
  ] },
  { key: "account", name: "Your account", steps: [
    { at: ["#obeya-user-pop"], show: { menu: true }, title: "Your account", text: "Your commands, clearing your own history, and signing out. Take the tour again from here." },
  ] },
];

interface At extends Step {
  part: Part;
  pi: number;
  k: number;
}

const STEPS: At[] = TOUR.flatMap((part, pi) => part.steps.map((step, k) => ({ ...step, part, pi, k })));

/** The hooks known so far: given through tourShows, or found in the parts' files. */
const hooks: Partial<ShowHooks> = {};

/**
 * Hands the tour the quiet show hooks of a part, for a part that would
 * rather call in than be looked up. @param {Partial<ShowHooks>} h
 */
export function tourShows(h: Partial<ShowHooks>): void {
  Object.assign(hooks, h);
}

/** Looks up the hooks the parts' files export, where they do. */
async function findHooks(): Promise<void> {
  const find = async (load: () => Promise<unknown>, name: keyof ShowHooks): Promise<void> => {
    if (hooks[name]) return;
    try {
      const fn = ((await load()) as Record<string, unknown>)[name];
      if (typeof fn === "function" && !hooks[name]) Object.assign(hooks, { [name]: fn });
    } catch {
      // A part that would not load shows nothing in the tour.
    }
  };
  await find(() => import("./mega.js"), "showMega");
  await find(() => import("./milestones.js"), "showBoard");
  await find(() => import("./board.js"), "showBoard");
  await find(() => import("./side.js"), "showSide");
}

/** The running tour of the page, once mounted. */
let tour: { start(back: HTMLElement | null): void } | null = null;

/**
 * Starts the tour at its first step, from the press `back` (the focus
 * goes back to it when the tour ends). Does nothing while one runs.
 * @param {HTMLElement | null} [back]
 */
export function startTour(back: HTMLElement | null = null): void {
  tour?.start(back);
}

export function mountTour(ctx: ViewCtx): void {
  const d = ctx.document;
  const w = d.defaultView;
  const dlg = d.getElementById("obeya-tour") as HTMLDialogElement | null;
  if (!dlg || !w) return;
  void findHooks();
  let at: number | null = null;
  let back: HTMLElement | null = null;
  let frame = 0;
  let seen: Element | null = null;
  const opened = { sheet: false, side: false, mega: false, menu: false };
  const el = <K extends keyof HTMLElementTagNameMap>(tag: K, cls?: string | null, text?: string): HTMLElementTagNameMap[K] => {
    const e = d.createElement(tag);
    if (cls) e.className = cls;
    if (text !== undefined) e.textContent = text;
    return e;
  };
  const sheetOpen = (): boolean => !!(d.getElementById("obeya-sheet") as HTMLDialogElement | null)?.open;
  // The person's own Milestones view, open before the tour came: the
  // tour shows it as it is and leaves it open.
  const boardOpen = (): boolean =>
    sheetOpen() && (!!d.querySelector("#obeya-sheet .obeya-board-cols") || routeFromLocation(w.location, baseOf(d)).view === "milestones");

  // What a step shows, opened quietly so that the address is not written;
  // what the tour opened, and only that, it closes again.
  const show = (s: Show, part: Part | null): void => {
    const mega = s.mega ?? null;
    if (hooks.showMega && (mega !== null || opened.mega)) {
      hooks.showMega(mega);
      opened.mega = mega !== null;
    }
    if (hooks.showBoard) {
      if (s.board && !opened.sheet && !boardOpen()) {
        hooks.showBoard(true);
        opened.sheet = true;
      } else if (!s.board && opened.sheet) {
        hooks.showBoard(false);
        opened.sheet = false;
      }
    }
    if (s.menu && !accountMenuOpen(d)) {
      showAccountMenu(true);
      opened.menu = true;
    } else if (!s.menu && opened.menu) {
      showAccountMenu(false);
      opened.menu = false;
    }
    if (hooks.showSide) {
      const toggle = d.getElementById("obeya-side-toggle");
      const side = !!part?.side && !!toggle && w.getComputedStyle(toggle).display !== "none";
      if (side !== opened.side) {
        opened.side = side;
        hooks.showSide(side);
      }
    }
  };

  const go = (i: number): void => {
    if (at !== null && i >= 0 && i < STEPS.length) {
      at = i;
      draw();
    }
  };

  const end = (): void => {
    if (at === null) return;
    at = null;
    if (frame) w.cancelAnimationFrame?.(frame);
    frame = 0;
    show({}, null);
    dlg.close();
    dlg.replaceChildren();
    const box = d.getElementById("obeya-box");
    (back && back.isConnected ? back : box)?.focus();
  };

  // Each frame, the hole follows the part (a menu or the board draws late,
  // or the window is resized) and the card sits beside it where there is
  // room. data-obeya-points says whether the part is on the page: "yes",
  // "no" (not there, or not yet), or "none" for a step that points at
  // nothing.
  const place = (once?: boolean): void => {
    if (at === null) return;
    const step = STEPS[at];
    if (!step) return;
    // A part in the page but hidden (a menu not shown) is not there.
    const found = (step.at ?? []).map((s) => d.querySelector(s)).filter((x): x is Element => !!x && !x.closest("[hidden]"));
    const t = found.find((x) => x.getClientRects().length > 0 && x.getBoundingClientRect().width > 0);
    dlg.dataset.obeyaPoints = !step.at ? "none" : found.length ? "yes" : "no";
    dlg.classList.toggle("obeya-tour-free", !t);
    const hole = dlg.querySelector<HTMLElement>(".obeya-tour-hole");
    const card = dlg.querySelector<HTMLElement>(".obeya-tour-card");
    const narrow = !!w.matchMedia?.("(max-width: 700px)").matches;
    if (t && seen !== t) {
      seen = t;
      t.scrollIntoView?.({ block: narrow ? "start" : "nearest" });
    }
    if (t && hole && card) {
      const r = t.getBoundingClientRect();
      const W = w.innerWidth, H = w.innerHeight, pad = 6, gap = 14, room = 8;
      const x = Math.max(4, r.left - pad), y = Math.max(4, r.top - pad);
      const x2 = Math.min(W - 4, r.right + pad), y2 = Math.min(H - 4, r.bottom + pad);
      Object.assign(hole.style, { left: x + "px", top: y + "px", width: x2 - x + "px", height: y2 - y + "px" });
      if (!narrow) {
        const cw = card.offsetWidth, ch = card.offsetHeight;
        let left: number, top: number;
        if (H - y2 >= ch + gap + room) [top, left] = [y2 + gap, x];
        else if (y >= ch + gap + room) [top, left] = [y - gap - ch, x];
        else if (W - x2 >= cw + gap + room) [left, top] = [x2 + gap, y];
        else if (x >= cw + gap + room) [left, top] = [x - gap - cw, y];
        else [left, top] = [x + (x2 - x - cw) / 2, y + (y2 - y - ch) / 2];
        card.style.left = Math.min(Math.max(16, left), W - cw - 16) + "px";
        card.style.top = Math.min(Math.max(16, top), H - ch - 16) + "px";
      }
    } else if (card) {
      card.style.left = card.style.top = "";
    }
    if (!once && w.requestAnimationFrame) frame = w.requestAnimationFrame(() => place());
  };

  const draw = (): void => {
    if (at === null) return;
    const i = at;
    const step = STEPS[i];
    if (!step) return;
    const first = i === 0;
    const last = i === STEPS.length - 1;
    show(step.show ?? {}, step.part);
    // The board is a modal of its own: the tour goes back on top of it.
    if (sheetOpen()) {
      dlg.close();
      dlg.showModal();
    }
    const card = el("section", "obeya-tour-card");
    const parts = el("ol", "obeya-tour-parts");
    parts.setAttribute("aria-label", "Parts of the tour");
    TOUR.forEach((part, pi) => {
      const b = el("button", null, part.name);
      b.type = "button";
      if (pi === step.pi) b.setAttribute("aria-current", "step");
      b.addEventListener("click", () => go(STEPS.findIndex((x) => x.pi === pi)));
      const li = el("li");
      li.append(b);
      parts.append(li);
    });
    const h = el("h2", null, step.title);
    h.id = "obeya-tour-title";
    const foot = el("div", "obeya-tour-foot");
    const leave = el("button", "obeya-tour-leave", first ? "Not now" : "Leave the tour");
    leave.type = "button";
    leave.addEventListener("click", end);
    const n = step.part.steps.length;
    foot.append(leave, el("span", "obeya-tour-n", n > 1 ? step.k + 1 + " of " + n : ""));
    if (!first) {
      const prev = el("button", "obeya-btn", "Back");
      prev.type = "button";
      prev.addEventListener("click", () => go(i - 1));
      foot.append(prev);
    }
    const after = STEPS[i + 1];
    const next = el("button", "obeya-btn obeya-primary", first ? "Start the tour" : last || !after ? "Done" : after.pi !== step.pi ? "Next: " + after.part.name : "Next");
    next.type = "button";
    next.addEventListener("click", () => (last ? end() : go(i + 1)));
    foot.append(next);
    // A way out at the card's top right, as its foot has (D41).
    const x = el("button", "obeya-tour-x", "×");
    x.type = "button";
    x.setAttribute("aria-label", "Leave the tour");
    x.addEventListener("click", end);
    card.append(parts, h, el("p", null, step.text), foot, x);
    // Said aloud as each step comes, since the light on the page is not
    // seen by everyone; the words say where the part is.
    const words = step.title + ". " + step.text;
    const old = dlg.querySelector(".obeya-tour-said");
    const said = old ?? el("p", "obeya-tour-said", words);
    said.setAttribute("aria-live", "polite");
    dlg.replaceChildren(el("div", "obeya-tour-hole"), card, said);
    said.textContent = words;
    dlg.dataset.obeyaStep = step.part.key + "-" + (step.k + 1);
    seen = null;
    next.focus();
    place(true);
  };

  tour = {
    start(from: HTMLElement | null): void {
      if (at !== null) return;
      // The mark that the tour was offered: it opens on its own only once.
      void ctx.source.request("POST", "/toured", "{}");
      back = from;
      at = 0;
      dlg.showModal();
      draw();
      if (w.requestAnimationFrame) frame = w.requestAnimationFrame(() => place());
    },
  };

  createRoot(() => {
    dlg.addEventListener("cancel", (e) => {
      e.preventDefault();
      end();
    });
    // Clicks in the tour stay in it: the page's own "click outside" closes
    // nothing the tour has opened.
    dlg.addEventListener("click", (e) => e.stopPropagation());
    dlg.addEventListener("keydown", (e) => {
      if (at === null) return;
      if (e.key === "ArrowRight") {
        e.preventDefault();
        if (at === STEPS.length - 1) end();
        else go(at + 1);
      } else if (e.key === "ArrowLeft") {
        e.preventDefault();
        go(at - 1);
      }
    });
  });

  // A person's first sign-in offers the tour, once: the annex keeps that
  // it was offered, and the page store has the mark from /state before
  // any part mounts. A mark that cannot be read (null) offers nothing, and
  // a page that opens on a dialog leaves it for the next visit.
  if (ctx.store.state.toured === false && !d.querySelector("dialog[open]")) {
    w.setTimeout(() => {
      if (!d.querySelector("dialog[open]")) startTour(null);
    }, LAG_SHORT);
  }
}
