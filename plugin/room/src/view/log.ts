// The logbook (U4): the issue of the open chat's ticket as the tracker has
// it, beside the chat on a wide screen (the prototype's commentsNode,
// hideLog and drawLog, 3269 to 3441): its head with the way to the issue,
// its state and opener, its labels, its text, then its comments in order
// on a timeline, and the pull request's preview at its foot while it
// serves. The person may put it away; this browser keeps that choice, and
// the press that brings it back leads the chat's corner (topic.ts).
import type { ViewCtx } from "./types.js";
import { createRoot, html, insert } from "./solid.js";
import { ago } from "./text.js";
import { md } from "./md.js";
import { chatAddress } from "./route.js";
import type { LogEntry, TicketRow, TicketView, World } from "./topic.js";
import { icon, initial, keep, kept, onPress, TRACKER_MARK, useWorld } from "./topic.js";
import { closedOf, closeWordsOf, stageOf } from "./progress.js";
import { homeOf, openPreview, previewOf, scaled } from "./preview.js";
import type { Served } from "./preview.js";

/** Where this browser keeps the logbook's preview folded. */
export const PREVIEW_FOLDED = "obeya-preview-folded";
const MORE = "Show the whole ticket";
const GH = '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M9 2.5h4.5V7M13.5 2.5 7.5 8.5M12 9.5v3.5a.5.5 0 0 1-.5.5h-8a.5.5 0 0 1-.5-.5v-8a.5.5 0 0 1 .5-.5H7" stroke="currentColor" stroke-width="1.5" fill="none" stroke-linecap="round" stroke-linejoin="round"/></svg>';

/** The pill's look by the ticket's stage. */
const PILL: Record<string, string> = { ship: "done", build: "run", plan: "run", stop: "ask", ask: "ask", approve: "wait", review: "wait" };

/** One event of the timeline, as it reads. */
export interface LogEvent {
  who: string;
  bot: boolean;
  closed: boolean;
  head: string;
  text: string;
  dup: number | null;
}

/** What the logbook shows of a ticket. Pure. */
export interface LogModel {
  n: number;
  url: string;
  pill: string;
  says: string;
  by: string;
  at: string;
  labels: string[];
  text: string;
  events: LogEvent[];
  preview: Served | null;
}

/** A factory's account, which the tracker marks as a bot. Pure. @param {string} who */
const isBot = (who: string): boolean => /\[bot\]$/.test(who);

/**
 * The logbook's model from the ticket's view and its row. The issue's
 * opening is its head, not an event; every other entry is one, a
 * closing as who closed it and as what. Pure: `nowMs` is the clock's.
 * @param {TicketView} v @param {TicketRow | null} row @param {number} nowMs @param {string} home the room's own origin, never framed
 */
export function logModel(v: TicketView, row: TicketRow | null, nowMs: number, home = ""): LogModel {
  const first = v.log.find((e) => e.kind === "opened");
  const closed = closedOf(v);
  const stage = stageOf(v, row);
  const event = (e: LogEntry): LogEvent => {
    if (e.kind === "closed") {
      const as = closeWordsOf(e).as;
      const of = e.reason === "duplicate" ? e.of : null;
      return { who: e.who, bot: isBot(e.who), closed: true, head: " closed this" + (as ? " as " + as : "") + " " + ago(e.at, nowMs), text: "", dup: of };
    }
    return { who: e.who, bot: isBot(e.who), closed: false, head: " " + (isBot(e.who) ? "the factory, " : "") + "commented " + ago(e.at, nowMs), text: e.text, dup: null };
  };
  return {
    n: v.issue,
    url: v.url || (row ? row.url : ""),
    pill: closed ? "done" : (PILL[stage] ?? "go"),
    says: closed ? closed.says : (row && row.says) || v.says || "open",
    by: (first && first.who) || (row ? row.author : ""),
    at: first && first.at ? ago(first.at, nowMs) : "",
    labels: row ? row.labels : [],
    text: v.text,
    events: v.log.filter((e) => e.kind !== "opened").map(event),
    preview: previewOf(v.tryIt ?? (row ? row.tryIt : null), stage, home),
  };
}

/** The issue's text, or a comment's, as markup the one renderer escaped first. */
function mdNode(cls: string, text: string): HTMLElement {
  const el = html`<div class=${cls}></div>` as HTMLElement;
  el.innerHTML = md(text);
  return el;
}

/** The logbook's head: its mark, the way to the issue, the press that hides it. */
function headNode(world: World, n: number, url: string): HTMLElement {
  const d = world.ctx.document;
  const head = html`<div class="obeya-log-head"></div>` as HTMLElement;
  const h2 = html`<h2></h2>` as HTMLElement;
  h2.append(icon(d, TRACKER_MARK), "Logbook");
  head.append(h2);
  if (/^https?:\/\//.test(url)) {
    const a = html`<a class="obeya-gh" target="_blank" rel="noopener noreferrer"></a>` as HTMLAnchorElement;
    a.setAttribute("href", url);
    a.append(icon(d, GH), "Open issue #" + n);
    head.append(a);
  }
  head.append(onPress(html`<button class="obeya-act obeya-log-hide" type="button" title="Hide the logbook" aria-label="Hide the logbook">×</button>` as HTMLButtonElement, () => world.hideLog(true)));
  return head;
}

/** The preview's section: a locked picture to look at, with its address under it (D42). */
function previewNode(world: World, n: number, p: Served): { node: HTMLElement; stop: () => void } {
  const w = world.ctx.document.defaultView;
  const pv = html`<section class="obeya-log-pv" aria-label=${"Preview of #" + n}><div class="obeya-log-pv-head"><h3><button class="obeya-log-pv-fold" type="button" aria-controls="obeya-log-pv-body">Preview</button></h3><button class="obeya-log-pv-big" type="button">Enlarge</button></div><div class="obeya-log-pv-body" id="obeya-log-pv-body"><div><div class="obeya-log-pv-wrap"><div class="obeya-pv-stage obeya-log-pv-stage"></div><button class="obeya-log-pv-over" type="button" aria-label=${"Enlarge the preview of #" + n}></button></div><p class="obeya-log-pv-url">${p.url}</p></div></div></section>` as HTMLElement;
  const fold = pv.querySelector(".obeya-log-pv-fold") as HTMLButtonElement;
  const body = pv.querySelector(".obeya-log-pv-body") as HTMLElement;
  // The heading folds the picture up and unfolds it down; this browser
  // keeps the choice, one for every ticket (D42).
  let folded = kept(w, PREVIEW_FOLDED) === "1";
  const setFold = (yes: boolean): void => {
    pv.classList.toggle("obeya-folded", yes);
    fold.setAttribute("aria-expanded", String(!yes));
    body.toggleAttribute("inert", yes);
  };
  setFold(folded);
  onPress(fold, () => {
    folded = !folded;
    setFold(folded);
    keep(w, PREVIEW_FOLDED, folded);
  });
  const big = (): void => openPreview(world.ctx, p.url, n);
  onPress(pv.querySelector(".obeya-log-pv-big") as HTMLButtonElement, big);
  onPress(pv.querySelector(".obeya-log-pv-over") as HTMLButtonElement, big);
  const stop = scaled(pv.querySelector(".obeya-log-pv-stage") as HTMLElement, p, true);
  return { node: pv, stop };
}

/** The timeline's events, in order. */
function timeline(world: World, m: LogModel): HTMLElement {
  const tl = html`<ol class="obeya-log-tl"></ol>` as HTMLElement;
  for (const e of m.events) {
    const ev = html`<li class=${"obeya-log-ev" + (e.closed ? " obeya-log-closed" : "")}><span class=${"obeya-av" + (e.bot ? " obeya-factory" : "")}>${initial(e.who)}</span><div class="obeya-log-ev-head"><b>${e.who}</b>${e.head}</div></li>` as HTMLElement;
    if (!e.closed) ev.append(mdNode("obeya-log-ev-text", e.text));
    else if (e.dup !== null) {
      const of = e.dup;
      const dup = html`<div class="obeya-log-ev-text obeya-log-dup">Duplicate of </div>` as HTMLElement;
      const a = html`<a class="obeya-t-link" href=${chatAddress(world.ctx.document, { n: of })}>${"#" + of}</a>` as HTMLAnchorElement;
      onPress(a, (x) => {
        x.preventDefault();
        world.go({ chat: { n: of }, view: null, plan: false, list: null, q: "", m: null }, "push");
      });
      dup.append(a);
      ev.append(dup);
    }
    tl.append(ev);
  }
  return tl;
}

/** The issue's state and opener, its labels, its text and its comments. */
function bodyNode(world: World, m: LogModel): HTMLElement {
  const body = html`<div class="obeya-log-body"><div class="obeya-log-meta"><span class="obeya-pill">${m.says}</span><span>${m.by ? (html`<b>${m.by}</b>` as HTMLElement) : null}${" opened this" + (m.at ? " " + m.at : "")}</span></div></div>` as HTMLElement;
  (body.querySelector(".obeya-pill") as HTMLElement).dataset.obeyaState = m.pill;
  if (m.labels.length) {
    const ul = html`<ul class="obeya-log-labels" aria-label="Labels"></ul>` as HTMLElement;
    for (const l of m.labels) ul.append(html`<li class="obeya-log-label">${l}</li>` as HTMLElement);
    body.append(ul);
  }
  const text = mdNode("obeya-log-text obeya-sheet-text", m.text);
  body.append(text);
  // With comments below, a long text is held to half the column, with a
  // press to read it all, so the comments stay in sight.
  if (m.events.length) {
    text.classList.add("obeya-held");
    const more = html`<button class="obeya-log-more" type="button" aria-expanded="false">${MORE}</button>` as HTMLButtonElement;
    onPress(more, () => {
      const held = text.classList.toggle("obeya-held");
      more.textContent = held ? MORE : "Show less";
      more.setAttribute("aria-expanded", String(!held));
    });
    body.append(more);
    const w = world.ctx.document.defaultView;
    w?.requestAnimationFrame?.(() => {
      if (text.scrollHeight <= text.clientHeight + 1) {
        text.classList.remove("obeya-held");
        more.remove();
      }
    });
    body.append(timeline(world, m));
  } else body.append(html`<p class="obeya-no-comments">No comments yet.</p>` as HTMLElement);
  return body;
}

/** The logbook column, from the world as it stands. */
export function mountLog(ctx: ViewCtx): void {
  const d = ctx.document;
  const log = d.getElementById("obeya-log");
  if (!log) return;
  const page = d.querySelector(".obeya-page");
  const world = useWorld(ctx);
  let stop: (() => void) | null = null;
  const draw = (): Node[] | null => {
    stop?.();
    stop = null;
    const s = world.now;
    // Only a filed ticket has a logbook; a chat with none, or one put away, leaves the room to the chat.
    const n = s.n;
    page?.classList.toggle("obeya-has-log", n !== null && !s.logHidden);
    if (n === null || s.logHidden) return null;
    const row = world.row(n);
    const v = s.view;
    if (!v) {
      const wait = s.viewDown
        ? (html`<div class="obeya-log-body"><p class="obeya-no-comments">${s.viewWhy}</p></div>` as HTMLElement)
        : (html`<div class="obeya-log-body"><div class="obeya-skel-wrap"><div class="obeya-skel"></div><div class="obeya-skel"></div><div class="obeya-skel"></div></div></div>` as HTMLElement);
      return [headNode(world, n, row ? row.url : ""), wait];
    }
    const m = logModel(v, row, Date.now(), homeOf(d));
    const out: Node[] = [headNode(world, n, m.url), bodyNode(world, m)];
    if (m.preview) {
      const pv = previewNode(world, n, m.preview);
      stop = pv.stop;
      out.push(pv.node);
    }
    return out;
  };
  createRoot(() => {
    insert(log, () => {
      world.seen();
      return draw();
    });
  });
}
