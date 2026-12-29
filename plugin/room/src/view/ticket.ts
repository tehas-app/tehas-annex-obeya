// The ticket view and its pin (U4): the whole ticket in the shared sheet
// while the address says view=ticket (the prototype's showTicket,
// renderTicket and closeSheet, 3442 to 3557). Its head never scrolls: the
// title, the ticket's state and opener, then the pin with the compact
// tracker, the details folded under it, the frozen band, what cannot be
// read, and the presses' row; below them the text and the comments
// scroll, then the place to write a comment (comment.ts, D54), and the foot
// has the way to the issue. The sheet is shared with
// the board and the Commands view: this part draws and closes it only for
// view=ticket, and clears only what it drew.
import type { ViewCtx } from "./types.js";
import { createEffect, createRoot, html } from "./solid.js";
import { ago } from "./text.js";
import { md } from "./md.js";
import type { World } from "./topic.js";
import { icon, initial, numOf, onPress, useWorld } from "./topic.js";
import { commentPlace } from "./comment.js";
import { closedOf, frozenBand, frozenOf, pendingLine, progressNode, PULLS_UNREAD, stageOf, stagesOf } from "./progress.js";

const GH = '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M9 2.5h4.5V7M13.5 2.5 7.5 8.5M12 9.5v3.5a.5.5 0 0 1-.5.5h-8a.5.5 0 0 1-.5-.5v-8a.5.5 0 0 1 .5-.5H7" stroke="currentColor" stroke-width="1.5" fill="none" stroke-linecap="round" stroke-linejoin="round"/></svg>';
const PILL: Record<string, string> = { done: "done", ship: "done", build: "run", plan: "run", stop: "ask", review: "wait", idea: "wait", queue: "go" };

/** What fills the pin's row of presses: U5's, given the ticket and the row. */
type Fill = (n: number, row: HTMLElement) => void;
const fills = new Set<Fill>();
const refills = new Set<() => void>();

/**
 * The seam for the ticket's presses (U5): `fill` is called with the
 * ticket's number and the pin's actions row (`.obeya-t-actions
 * .obeya-in-sheet`, role group, named Actions) each time the pin is drawn.
 * The row goes into the pin, last, once it has a press in it, then or
 * later; a pin with nothing else in it, as an epic's, comes into the view
 * under its head with the row. A row filled after the view was drawn
 * again, or closed, is dropped.
 * @param {(n: number, row: HTMLElement) => void} fill
 */
export function pinActions(fill: Fill): void {
  fills.add(fill);
  for (const again of refills) again();
}

/**
 * The pin's row, filled by the presses' seam, put in the pin once it has
 * children; `shown` then puts the pin in the view if it is not yet.
 * Gives the way to stop waiting for a late fill.
 */
function actionsRow(d: Document, pin: HTMLElement, n: number, shown: () => void): () => void {
  const row = html`<div class="obeya-t-actions obeya-in-sheet" role="group" aria-label="Actions"></div>` as HTMLElement;
  for (const fill of fills) fill(n, row);
  const place = (): boolean => {
    if (!row.children.length) return false;
    if (row.parentElement !== pin) pin.append(row);
    shown();
    return true;
  };
  if (place()) return () => undefined;
  // A row the presses fill later, once their answers are read, goes in then.
  // The page's window watches it: a node fresh from a template may belong
  // to the template's own document, which has none.
  const w = d.defaultView as (Window & { MutationObserver?: typeof MutationObserver }) | null;
  if (!w || !w.MutationObserver) return () => undefined;
  const watch = new w.MutationObserver(() => {
    if (place()) watch.disconnect();
  });
  watch.observe(row, { childList: true });
  return () => watch.disconnect();
}

/** The head of the ticket view: its number and title, its kind, state and opener, and the close press. */
function headNode(world: World, n: number, epic: boolean, title: string, meta: (Node | string)[], close: () => void): HTMLElement {
  const d = world.ctx.document;
  const head = html`<div class="obeya-sheet-head"><div><h2 id="obeya-sheet-title"></h2><div class="obeya-sheet-meta"></div></div><button class="obeya-close" type="button" aria-label="Close">×</button></div>` as HTMLElement;
  (head.querySelector("h2") as HTMLElement).append(numOf(d, n, epic, "obeya-num"), title);
  (head.querySelector(".obeya-sheet-meta") as HTMLElement).append(...meta);
  onPress(head.querySelector(".obeya-close") as HTMLButtonElement, close);
  return head;
}

/** A section of the body, headed. */
function sec(title: string, node: Node): HTMLElement {
  const s = html`<section class="obeya-sheet-sec"><h3>${title}</h3></section>` as HTMLElement;
  s.append(node);
  return s;
}

/** Markup from the one renderer, which escapes every source character first. */
function mdNode(cls: string, text: string): HTMLElement {
  const el = html`<div class=${cls}></div>` as HTMLElement;
  el.innerHTML = md(text);
  return el;
}

/** A drawing of the ticket view: its nodes, its pin (drawn or still to come), and what stops it. */
interface Drawn {
  nodes: Node[];
  /** The view's foot, which the place for a comment stands over; null while the ticket is not read. */
  foot: HTMLElement | null;
  pin: HTMLElement | null;
  stop: () => void;
}

/**
 * The ticket view of ticket `n`, as the world has it: placeholders until
 * its view is read, unreadable when it cannot be.
 */
function drawSheet(world: World, n: number, close: () => void): Drawn {
  const ctx = world.ctx;
  const s = world.now;
  const v = s.view;
  const row = world.row(n);
  const epic = (s.chat && (s.chat.kind === "epic" || s.chat.joined) && s.chat.ticket === n) || !!(row && row.isEpic);
  const title = (v && v.title) || (row && row.title) || (s.chat && s.chat.title) || "";
  if (!v) {
    const head = headNode(world, n, epic, title, s.viewDown ? [] : ["Reading the ticket…"], close);
    const body = html`<div class="obeya-sheet-body"></div>` as HTMLElement;
    if (s.viewDown) body.append(html`<p class="obeya-no-comments">${s.viewWhy}</p>` as HTMLElement);
    else body.append(html`<div class="obeya-skel-wrap"><div class="obeya-skel"></div><div class="obeya-skel"></div><div class="obeya-skel"></div></div>` as HTMLElement);
    return { nodes: [head, body], foot: null, pin: null, stop: () => undefined };
  }
  const nowMs = Date.now();
  const stage = stageOf(v, row);
  const closed = closedOf(v);
  const first = v.log.find((e) => e.kind === "opened");
  const author = (row && row.author) || (first && first.who) || "";
  const pill = html`<span class="obeya-pill">${closed ? closed.says : (row && row.says) || v.says || "open"}</span>` as HTMLElement;
  pill.dataset.obeyaState = closed ? "done" : (PILL[stage] ?? "go");
  const meta: (Node | string)[] = [html`<span class=${"obeya-tag " + (epic ? "obeya-k-epic" : "obeya-k-ticket")}>${epic ? "Epic" : "Ticket"}</span>` as HTMLElement, pill];
  if (author) meta.push(html`<span>opened by <span class="obeya-mention">${"@" + author}</span>${first && first.at ? " " + ago(first.at, nowMs) : ""}</span>` as HTMLElement);
  const head = headNode(world, n, epic, title, meta, close);

  // The progress and the presses belong to the view's head, which never
  // scrolls: the compact tracker first, then the notes about the ticket,
  // then its presses as one row with no heading.
  const pin = html`<section class="obeya-sheet-pin" aria-label="Progress and actions"></section>` as HTMLElement;
  if (!epic) {
    pin.append(progressNode(stagesOf(v, stage, true), closed ? null : v.detail, true, () => undefined, nowMs));
    if (frozenOf(v, row)) pin.append(frozenBand(ctx, n, stage, "in its chat"));
    if (v.changesUnread) pin.append(pendingLine(PULLS_UNREAD));
  }
  // A pin empty when drawn comes in under the head once its row has a press, while this head is shown.
  const stop = actionsRow(ctx.document, pin, n, () => {
    if (!pin.isConnected && head.isConnected) head.after(pin);
  });

  const body = html`<div class="obeya-sheet-body"></div>` as HTMLElement;
  body.append(sec("Ticket", mdNode("obeya-sheet-text", v.text)));
  const parts = row ? row.parts : [];
  if (parts.length) {
    const pl = html`<div class="obeya-parts-list"></div>` as HTMLElement;
    for (const k of parts) {
      const p = world.row(k);
      const r = html`<button class=${"obeya-row obeya-s-" + (p ? p.stage : "queue")} type="button"><span class="obeya-dot"></span><span class="obeya-num">${"#" + k}</span><span class="obeya-t">${p ? p.title : ""}</span><span class="obeya-m">${p ? p.says : ""}</span></button>` as HTMLElement;
      onPress(r, () => world.go({ chat: { n: k }, view: "ticket", plan: false, list: null, q: "", m: null }, "push"));
      pl.append(r);
    }
    body.append(sec(epic ? "Pieces" : "Sub-tickets", pl));
  }
  const said = v.log.filter((e) => e.kind !== "opened" && e.kind !== "closed");
  const cm = html`<div class="obeya-comments"></div>` as HTMLElement;
  if (!said.length) cm.append(html`<p class="obeya-no-comments">No comments yet.</p>` as HTMLElement);
  for (const e of said) {
    const bot = /\[bot\]$/.test(e.who);
    const c = html`<div class="obeya-comment"><span class=${"obeya-av" + (bot ? " obeya-factory" : "")}>${initial(e.who)}</span><div class="obeya-comment-box"><div class="obeya-comment-head"><b>${e.who}</b><span>${bot ? "the factory" : ""}</span><span>${ago(e.at, nowMs)}</span></div></div></div>` as HTMLElement;
    (c.querySelector(".obeya-comment-box") as HTMLElement).append(mdNode("obeya-comment-text", e.text));
    cm.append(c);
  }
  body.append(sec("Comments" + (said.length ? " (" + said.length + ")" : ""), cm));

  const foot = html`<div class="obeya-sheet-foot"></div>` as HTMLElement;
  const url = v.url || (row ? row.url : "");
  if (/^https?:\/\//.test(url)) {
    const a = html`<a class="obeya-gh" target="_blank" rel="noopener noreferrer"></a>` as HTMLAnchorElement;
    a.setAttribute("href", url);
    a.append(icon(ctx.document, GH), "Open issue #" + n);
    foot.append(a);
  }
  foot.append(onPress(html`<button class="obeya-btn" type="button">Close</button>` as HTMLButtonElement, close));
  return { nodes: [head, ...(pin.children.length ? [pin] : []), body, foot], foot, pin, stop };
}

/** The ticket view in the shared sheet, while the address says view=ticket. */
export function mountTicket(ctx: ViewCtx): void {
  const d = ctx.document;
  const sheet = d.getElementById("obeya-sheet") as HTMLDialogElement | null;
  if (!sheet) return;
  const world = useWorld(ctx);
  /** What this part drew in the sheet, so it clears only that, and how to let it go. */
  let drawn: Node[] = [];
  let mine = false;
  let drawnN: number | null = null;
  let letGo = (): void => undefined;
  // The place for a comment is one element for as long as the view shows its
  // ticket: a drawing again goes round it, so words being typed, the keyboard
  // and a composition under way are left alone.
  const place = commentPlace(world);
  const clear = (): void => {
    for (const x of drawn) if (x.parentNode === sheet) sheet.removeChild(x);
    drawn = [];
    drawnN = null;
    letGo();
    letGo = () => undefined;
  };
  // Closing the view, by its press or Escape, takes it out of the address.
  const close = (): void => {
    if (!mine) return;
    mine = false;
    clear();
    place.leave();
    if (sheet.open) sheet.close();
    const r = world.now.route;
    if (r.view === "ticket") world.go({ ...r, view: null }, "replace");
  };
  sheet.addEventListener("close", () => {
    if (mine) close();
  });
  sheet.addEventListener("click", (e) => {
    if (mine && e.target === sheet) close();
  });
  const draw = (): void => {
    const s = world.now;
    const n = s.route.view === "ticket" ? s.n : null;
    if (n === null) {
      if (!mine) return;
      mine = false;
      clear();
      place.leave();
      // Another view of the sheet draws in it now; only an address with no view closes it.
      if (!s.route.view && sheet.open) sheet.close();
      return;
    }
    // A drawing again of the same ticket keeps what the person opened and where they had scrolled.
    const same = drawnN === n;
    const more = same && !!(sheet.querySelector("details.obeya-pin-more") as HTMLDetailsElement | null)?.open;
    const top = same ? ((sheet.querySelector(".obeya-sheet-body") as HTMLElement | null)?.scrollTop ?? 0) : 0;
    createRoot((dispose) => {
      const next = drawSheet(world, n, close);
      clear();
      sheet.classList.remove("obeya-wide");
      place.show(n, s.view);
      const at = place.node.parentNode === sheet ? place.node : null;
      for (const x of next.nodes) sheet.insertBefore(x, x === next.foot ? null : at);
      if (next.foot && !at) sheet.insertBefore(place.node, next.foot);
      drawn = next.pin ? [...next.nodes, next.pin] : next.nodes;
      drawnN = n;
      letGo = () => {
        next.stop();
        dispose();
      };
      if (more) (sheet.querySelector("details.obeya-pin-more") as HTMLDetailsElement | null)?.setAttribute("open", "");
      const body = sheet.querySelector(".obeya-sheet-body") as HTMLElement | null;
      if (top && body) body.scrollTop = top;
    });
    mine = true;
    if (!sheet.open) sheet.showModal();
  };
  refills.add(() => {
    if (mine) draw();
  });
  createRoot(() => {
    createEffect(
      () => world.seen(),
      () => draw(),
    );
  });
}
