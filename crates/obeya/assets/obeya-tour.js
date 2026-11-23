// The tour: Obeya's documentation in the page itself, as the prototype has
// it (decision D4). A part of the tour per part of the page, each of a few
// steps that point at an area and say what it is for, never at each
// button. It opens once, on a person's first sign-in, and again from the
// account menu ("Take the tour"). It shows the real menus and views,
// quietly: the address keeps naming the view under the tour, and nothing is
// changed. When a part of the page is added, renamed or moved, its part of
// the tour changes with it, here and in the prototype's TOUR; the oracle's
// tour scenario fails while a step points at nothing. Loaded on first use.
import { button, css, el } from "./obeya-kit.js";

/**
 * A step: its title and words; `at`, the places it points at, the first one
 * on the page and drawn (none: the card sits in the middle); `show`, what to
 * open first. A part with `side` opens the side on a narrow screen.
 * @typedef {{ title: string, text: string, at?: string[], show?: { mega?: string, board?: boolean, menu?: boolean } }} Step
 * @typedef {{ key: string, name: string, side?: boolean, steps: Step[] }} Part
 */

/** @type {Part[]} */
export const TOUR = [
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
const STEPS = TOUR.flatMap((part, pi) => part.steps.map((step, k) => ({ ...step, part, pi, k })));

/** @type {any} */
let P = null;
/** @type {HTMLDialogElement | null} */
let dlg = null;
/** @type {number | null} */
let at = null;
/** @type {HTMLElement | null} */
let back = null;
/** @type {Element | null} */
let seen = null;
let frame = 0, lifted = false;
const opened = { sheet: false, side: false };

/**
 * Opens the tour at its start. `first`: on a first sign-in, by the page.
 * @param {any} page what the page gives the parts loaded later
 * @param {boolean} [first]
 */
export async function tour(page, first = false) {
  P = page;
  if (at != null) return;
  const d = P.d;
  css("obeya-tour");
  // Drawn once its stylesheet is in, or after a moment without it.
  const l = /** @type {HTMLLinkElement | null} */ (d.querySelector('link[data-obeya-css="obeya-tour"]'));
  if (l && !l.sheet) await new Promise((r) => { l.addEventListener("load", r, { once: true }); l.addEventListener("error", r, { once: true }); P.w.setTimeout(r, 800); });
  if (at != null) return;
  if (!dlg) {
    dlg = /** @type {HTMLDialogElement} */ (d.getElementById("obeya-tour"));
    dlg.addEventListener("cancel", (e) => { e.preventDefault(); end(); });
    // Clicks in the tour stay in it: the page's own "click outside" closes
    // nothing the tour has opened.
    dlg.addEventListener("click", (e) => e.stopPropagation());
    dlg.addEventListener("keydown", (e) => {
      if (at == null) return;
      if (e.key === "ArrowRight") { e.preventDefault(); if (at === STEPS.length - 1) end(); else go(at + 1); }
      else if (e.key === "ArrowLeft") { e.preventDefault(); go(at - 1); }
    });
  }
  // Offered once: the person's store keeps that it was.
  if (!P.S().toured) { P.set({ toured: true }); P.call("POST", P.api + "/toured", {}).catch(() => {}); }
  back = first ? /** @type {HTMLElement} */ (d.getElementById("obeya-box")) : /** @type {HTMLElement} */ (d.getElementById("obeya-user"));
  at = 0;
  dlg.showModal();
  draw();
  frame = P.w.requestAnimationFrame(() => place());
}

function end() {
  if (at == null || !dlg) return;
  at = null;
  P.w.cancelAnimationFrame(frame);
  show({}, null);
  dlg.close();
  dlg.replaceChildren();
  if (back && back.isConnected) back.focus();
}

/** @param {number} i */
function go(i) { if (at != null && i >= 0 && i < STEPS.length) { at = i; draw(); } }

/**
 * What a step shows, opened through the page's store without writing the
 * address. @param {NonNullable<Step["show"]>} s @param {Part | null} part
 */
function show(s, part) {
  const S = P.S(), d = P.d;
  /** @type {Record<string, any>} */
  const p = {};
  if ((S.mega || null) !== (s.mega || null)) p.mega = s.mega || null;
  if (s.board && !(S.sheet && S.sheet.kind === "milestones")) { p.sheet = { kind: "milestones", plan: null, want: false, save: "idle" }; opened.sheet = true; }
  else if (!s.board && opened.sheet) { opened.sheet = false; if (S.sheet && S.sheet.kind === "milestones") p.sheet = null; }
  if (Object.keys(p).length) P.set(p);
  if (p.sheet) P.loadReleases();
  const pop = /** @type {any} */ (d.getElementById("obeya-user-pop"));
  if (pop && pop.showPopover) {
    const open = popped(pop);
    if (s.menu && !open) pop.showPopover(); else if (!s.menu && open) pop.hidePopover();
  }
  const toggle = d.getElementById("obeya-side-toggle");
  const side = !!(part && part.side) && !!toggle && P.w.getComputedStyle(toggle).display !== "none";
  if (side !== opened.side) { opened.side = side; P.body.classList.toggle("obeya-side-open", side); }
}

function draw() {
  if (at == null || !dlg) return;
  const step = STEPS[at], first = at === 0, last = at === STEPS.length - 1, d = P.d;
  show(step.show || {}, step.part);
  // The board is a modal of its own, and so is the account menu's popover:
  // the tour goes back on top of them.
  if (/** @type {HTMLDialogElement} */ (d.getElementById("obeya-sheet")).open) { dlg.close(); dlg.showModal(); }
  const card = el("section", "obeya-tour-card");
  const parts = el("ol", "obeya-tour-parts");
  parts.setAttribute("aria-label", "Parts of the tour");
  TOUR.forEach((part, pi) => {
    const b = button(null, part.name, () => go(STEPS.findIndex((x) => x.pi === pi)));
    if (pi === step.pi) b.setAttribute("aria-current", "step");
    const li = el("li");
    li.append(b);
    parts.append(li);
  });
  const h = el("h2", null, step.title);
  h.id = "obeya-tour-title";
  const foot = el("div", "obeya-tour-foot");
  const n = step.part.steps.length;
  foot.append(button("obeya-tour-leave", first ? "Not now" : "Leave the tour", end), el("span", "obeya-tour-n", n > 1 ? step.k + 1 + " of " + n : ""));
  if (!first) foot.append(button("obeya-btn", "Back", () => go(/** @type {number} */ (at) - 1)));
  const after = STEPS[at + 1];
  const next = button("obeya-btn obeya-primary", first ? "Start the tour" : last ? "Done" : after.pi !== step.pi ? "Next: " + after.part.name : "Next",
    () => (last ? end() : go(/** @type {number} */ (at) + 1)));
  foot.append(next);
  // A way out at the card's top right, as its foot has (D41).
  const x = button("obeya-tour-x", "\u00d7", end);
  x.setAttribute("aria-label", "Leave the tour");
  card.append(parts, h, el("p", null, step.text), foot, x);
  // Said aloud as each step comes, since the light on the page is not seen
  // by everyone; the words say where the part is.
  const words = step.title + ". " + step.text;
  let said = dlg.querySelector(".obeya-tour-said");
  if (!said) { said = el("p", "obeya-tour-said"); said.setAttribute("aria-live", "polite"); }
  dlg.replaceChildren(el("div", "obeya-tour-hole"), card, said);
  said.textContent = words;
  dlg.dataset.obeyaStep = step.part.key + "-" + (step.k + 1);
  seen = null;
  lifted = false;
  next.focus();
  place(true);
}

/**
 * Each frame, the hole follows the part (a menu or the board draws late, or
 * the window is resized) and the card sits beside it where there is room.
 * data-obeya-points says whether the part is on the page: "yes", "no" (not
 * there, or not yet), or "none" for a step that points at nothing.
 * @param {boolean} [once]
 */
function place(once) {
  if (at == null || !dlg) return;
  const step = STEPS[at], d = P.d, w = P.w;
  const found = (step.at || []).map((s) => d.querySelector(s)).filter(Boolean);
  const t = found.find((x) => x.getClientRects().length && x.getBoundingClientRect().width > 0);
  dlg.dataset.obeyaPoints = !step.at ? "none" : found.length ? "yes" : "no";
  dlg.classList.toggle("obeya-tour-free", !t);
  const hole = /** @type {HTMLElement | null} */ (dlg.querySelector(".obeya-tour-hole")), card = /** @type {HTMLElement | null} */ (dlg.querySelector(".obeya-tour-card"));
  // The menus are popovers, drawn once they load: one that opens after the
  // tour would sit over it, so the tour goes back on top, once a step.
  const mega = d.getElementById("obeya-mega");
  if (step.show && step.show.mega && !lifted && mega && popped(mega)) {
    lifted = true;
    dlg.close();
    dlg.showModal();
    /** @type {HTMLElement | null} */ (dlg.querySelector(".obeya-tour-foot .obeya-primary"))?.focus();
  }
  const narrow = w.matchMedia("(max-width: 700px)").matches;
  // Once per step, the part is scrolled into view; on a phone to the top,
  // since the card covers the foot of the screen.
  if (t && seen !== t) { seen = t; t.scrollIntoView({ block: narrow ? "start" : "nearest" }); }
  if (t && hole && card) {
    const r = t.getBoundingClientRect(), W = w.innerWidth, H = w.innerHeight, pad = 6, gap = 14, room = 8;
    const x = Math.max(4, r.left - pad), y = Math.max(4, r.top - pad), x2 = Math.min(W - 4, r.right + pad), y2 = Math.min(H - 4, r.bottom + pad);
    Object.assign(hole.style, { left: x + "px", top: y + "px", width: x2 - x + "px", height: y2 - y + "px" });
    if (!narrow) {
      const cw = card.offsetWidth, ch = card.offsetHeight;
      let left, top;
      if (H - y2 >= ch + gap + room) { top = y2 + gap; left = x; }
      else if (y >= ch + gap + room) { top = y - gap - ch; left = x; }
      else if (W - x2 >= cw + gap + room) { left = x2 + gap; top = y; }
      else if (x >= cw + gap + room) { left = x - gap - cw; top = y; }
      else { left = x + (x2 - x - cw) / 2; top = y + (y2 - y - ch) / 2; }
      card.style.left = Math.min(Math.max(16, left), W - cw - 16) + "px";
      card.style.top = Math.min(Math.max(16, top), H - ch - 16) + "px";
    }
  } else if (card) { card.style.left = card.style.top = ""; }
  if (!once) frame = w.requestAnimationFrame(() => place());
}

/** Whether a popover is open; false where the browser has none. @param {Element} e */
function popped(e) {
  try { return e.matches(":popover-open"); } catch (_) { return false; }
}
