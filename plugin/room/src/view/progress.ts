// The progress panel and the frozen band (U4): a ticket's stages from Idea
// to Shipped, drawn the same in its chat and in its ticket view (the
// prototype's progressOf, drawProgress, frozenBand, openSession, 2107 to
// 2208, and progressNode, 2822, with the chat's band and pending lines,
// chatExtras, 2357 to 2364). The stages are industry's, from the ticket's
// view; a view with none draws them from the ticket's stage. The chat's
// line names only the stage the ticket is at; the ticket view's names
// every stage and folds the details under it.
import type { ViewCtx } from "./types.js";
import { createRoot, html, insert } from "./solid.js";
import { DOWN } from "./text.js";
import type { DetailPart, DetailRead, LogEntry, TicketRow, TicketView } from "./topic.js";
import { icon, onPress, useWorld } from "./topic.js";

/** The stages, as the prototype names them (D22: the first is Idea). */
export const PSTAGES: [string, string][] = [["idea", "Idea"], ["line", "In line"], ["plan", "Blueprint"], ["prod", "Production"], ["review", "Review"], ["ship", "Shipped"]];

/** Where each stage of a ticket's own word leaves the line, when the view gives no stages. */
const MARKS: Record<string, string[]> = {
  idea: ["now"],
  queue: ["done", "now"],
  plan: ["done", "done", "now"],
  build: ["done", "done", "done", "now"],
  review: ["done", "done", "done", "done", "wait"],
  stop: ["done", "done", "done", "stop"],
  ship: ["done", "done", "done", "done", "done", "done"],
};

/** What the pull requests say when industry could not read them. */
export const PULLS_UNREAD = "The pull requests cannot be read now.";
/** What the session says of the work. */
export const NEVER_PULLED = "Work in progress is never pulled from the production line.";

/** One stage as it is drawn. */
export interface StageShown {
  key: string;
  name: string;
  mark: string;
  small: string;
}

/** The ways a ticket closes, and how each reads (D15). */
const CLOSE_AS: [string, string, string][] = [["completed", "Done", "done"], ["not_planned", "Not planned", "not planned"], ["duplicate", "Duplicate", "a duplicate"]];

/** How a closing entry reads: the pill's words, and its words after "closed as". Pure. @param {LogEntry} e */
export function closeWordsOf(e: LogEntry): { says: string; as: string } {
  const as = CLOSE_AS.find(([k]) => k === e.reason);
  return { says: "Closed" + (as ? " (" + as[1].toLowerCase() + ")" : ""), as: as ? as[2] : "" };
}

/**
 * A ticket's closing, or null: only while its view says it is done, and
 * no reopening followed its last closing. Pure.
 * @param {TicketView | null} v
 */
export function closedOf(v: TicketView | null): { says: string; as: string } | null {
  if (!v || !(v.stage === "ship" || v.stateKind === "done")) return null;
  const e = [...v.log].reverse().find((x) => x.kind === "closed" || x.kind === "reopened");
  return e && e.kind === "closed" ? closeWordsOf(e) : null;
}

/**
 * A ticket's stages: industry's from its view, else from its stage's own
 * word. `full` names what each stage says; the chat's line says it under
 * the stage the ticket is at only. A closed ticket has left the line: no
 * stage is current or ticked, Shipped least of all. Pure.
 * @param {TicketView | null} v @param {string} stage @param {boolean} full
 */
export function stagesOf(v: TicketView | null, stage: string, full: boolean): StageShown[] {
  const named = (name: string, mark: string): string => (mark === "stop" ? name + ", paused" : name);
  let list: StageShown[];
  if (v && v.stages) {
    list = v.stages.map((x) => ({ key: x.key, name: named(x.name, x.mark), mark: x.mark, small: x.fact }));
  } else {
    const marks = MARKS[stage] ?? [];
    list = PSTAGES.map(([key, name], i) => ({ key, name: named(name, marks[i] ?? "todo"), mark: marks[i] ?? "todo", small: "" }));
  }
  if (closedOf(v)) return list.map((x) => ({ key: x.key, name: x.name.replace(/, paused$/, ""), mark: "todo", small: "" }));
  const at = Math.max(-1, ...list.map((x, i) => (x.mark === "todo" ? -1 : i)));
  return list.map((x, i) => ({ ...x, small: full || i === at ? x.small : "" }));
}

/** The ticket's stage word, from its view first and then its row. Pure. */
export const stageOf = (v: TicketView | null, row: TicketRow | null): string => (v && v.stage) || (row && row.stage) || "";

/** Whether the ticket is frozen, by its view's own word before its row's. Pure. */
export const frozenOf = (v: TicketView | null, row: TicketRow | null): boolean => (v ? v.frozen : !!(row && row.frozen));

/** What the band says the ticket is frozen while: its blueprint drawn, or its building. Pure. @param {string} stage */
export const frozenWhile = (stage: string): string => (stage === "plan" ? "its blueprint is drawn" : "it is being built");

/** The band's words, equal to the prototype's. Pure. @param {number} n @param {string} stage @param {string} where */
export function frozenWords(n: number, stage: string, where: string): [string, string] {
  return ["#" + n + " is frozen while " + frozenWhile(stage) + ".", " It cannot be paused or held until the work is done. Ask " + where + " how it is going; a change you ask for is kept and answered when the work is done."];
}

const SNOW = '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M8 1.5v13M2.4 4.75l11.2 6.5M2.4 11.25l11.2-6.5M6 2.8 8 4.5l2-1.7M6 13.2l2-1.7 2 1.7" stroke="currentColor" stroke-width="1.4" fill="none" stroke-linecap="round" stroke-linejoin="round"/></svg>';

/** The stages in a line: each its ring, its name and what it says. @param {StageShown[]} stages */
export function lineNode(stages: StageShown[]): HTMLElement {
  const line = html`<div class="obeya-line"></div>` as HTMLElement;
  for (const x of stages) {
    line.append(html`<div class=${"obeya-sn obeya-" + x.key + " obeya-" + x.mark}><span class="obeya-ring">${x.mark === "done" ? "✓" : x.mark === "stop" ? "!" : ""}</span><b>${x.name}</b><small>${x.small || " "}</small></div>` as HTMLElement);
  }
  return line;
}

/** One part of a line under the stages, in industry's parts. @param {DetailPart} p @param {number} nowMs */
function partNode(p: DetailPart, nowMs: number): HTMLElement {
  const s = html`<span></span>` as HTMLElement;
  if (p.kind === "what") s.append(html`<span class="obeya-what">${p.text}</span>` as HTMLElement);
  else if (p.kind === "link") {
    const a = html`<a target="_blank" rel="noopener noreferrer">${p.text}</a>` as HTMLAnchorElement;
    if (/^https?:\/\//.test(p.href)) a.setAttribute("href", p.href);
    s.append(p.pre, a, p.post);
  } else if (p.kind === "since") s.append(p.pre, html`<b>${Math.max(1, Math.round((nowMs / 1000 - p.at) / 60)) + " min"}</b>` as HTMLElement);
  else if (p.kind === "value") s.append(p.pre, html`<b>${p.value}</b>` as HTMLElement, p.post);
  else s.append(p.pre + p.text + p.post);
  return s;
}

/** The box under the stages: what is happening now. @param {DetailRead} d @param {number} nowMs */
export function detailNode(dt: DetailRead, nowMs: number): HTMLElement {
  const box = html`<div class=${"obeya-detail obeya-" + (dt.tone || "line")}></div>` as HTMLElement;
  for (const row of dt.rows) {
    const dl = html`<div class="obeya-dl"></div>` as HTMLElement;
    dl.append(...row.map((p) => partNode(p, nowMs)));
    box.append(dl);
  }
  if (dt.ticks) {
    const tk = html`<div class="obeya-ticks"></div>` as HTMLElement;
    for (let i = 1; i <= dt.ticks.total; i++) tk.append(html`<i class=${i < dt.ticks.at ? "obeya-d" : i === dt.ticks.at ? "obeya-n" : ""}></i>` as HTMLElement);
    box.append(tk);
  }
  return box;
}

/**
 * A ticket's progress node. The chat's (`full` false) is the compact line
 * with Details, which opens the ticket view; the ticket view's is the
 * line with every stage's note and the details folded under it.
 * @param {StageShown[]} stages @param {DetailRead | null} dt @param {boolean} full @param {() => void} details @param {number} nowMs
 */
export function progressNode(stages: StageShown[], dt: DetailRead | null, full: boolean, details: () => void, nowMs: number): HTMLElement {
  const inner = html`<div class="obeya-progress-in obeya-compact"></div>` as HTMLElement;
  inner.append(lineNode(stages));
  if (!full) {
    inner.append(onPress(html`<button class="obeya-progress-more" type="button">Details</button>` as HTMLButtonElement, details));
    return inner;
  }
  const wrap = html`<div class="obeya-progress"></div>` as HTMLElement;
  wrap.append(inner);
  if (!dt || !dt.rows.length) return wrap;
  const more = html`<details class="obeya-pin-more"><summary>Details</summary></details>` as HTMLElement;
  more.append(detailNode(dt, nowMs));
  wrap.append(more);
  return wrap;
}

/**
 * The band a frozen ticket shows: it cannot be paused, and where to ask
 * how it goes, with the session a press away.
 * @param {ViewCtx} ctx @param {number} n @param {string} stage @param {string} where
 */
export function frozenBand(ctx: ViewCtx, n: number, stage: string, where: string): HTMLElement {
  const d = ctx.document;
  const [lead, rest] = frozenWords(n, stage, where);
  const fz = html`<div class="obeya-frozen"></div>` as HTMLElement;
  fz.append(icon(d, SNOW), html`<p><b>${lead}</b>${rest}</p>` as HTMLElement);
  fz.append(onPress(html`<button class="obeya-btn obeya-session-btn" type="button">View session</button>` as HTMLButtonElement, () => openSession(ctx, n)));
  return fz;
}

/** A line that says what cannot be read, where it would be. @param {string} text */
export const pendingLine = (text: string): HTMLElement => html`<p class="obeya-pending">${text}</p>` as HTMLElement;

/** What a session piece says. Pure. */
export interface SessionPiece {
  run: string;
  live: boolean;
  next: number | null;
  text: string;
}

/** A session piece from an answer's body, or null when it does not read. Pure. @param {unknown} body */
export function readPiece(body: unknown): SessionPiece | null {
  if (!body || typeof body !== "object") return null;
  const b = body as Record<string, unknown>;
  return {
    run: typeof b.run === "string" ? b.run : "",
    live: b.live === true,
    next: typeof b.next === "number" && Number.isInteger(b.next) && b.next >= 0 ? b.next : null,
    text: typeof b.text === "string" ? b.text : "",
  };
}

/** How often a live session is read again, in ms. */
const EVERY = 2000;
/** The most text kept in the dialog; older lines go first. */
const KEEP = 512 * 1024;

/**
 * Opens the session of ticket `n`: the console of what the factory's
 * agent does, read a piece at a time through industry, following the end
 * while the work runs, until the person scrolls up. Text only.
 * @param {ViewCtx} ctx @param {number} n
 */
export function openSession(ctx: ViewCtx, n: number): void {
  const d = ctx.document;
  const w = d.defaultView;
  const dlg = d.createElement("dialog");
  dlg.className = "obeya-sheet obeya-wide obeya-session";
  dlg.setAttribute("aria-labelledby", "obeya-session-title");
  const parts = createRoot(() => {
    const head = html`<div class="obeya-sheet-head"><div><h2 id="obeya-session-title">${"Session of #" + n}</h2><div class="obeya-sheet-meta" role="status">Reading the session…</div></div><button class="obeya-btn" type="button" hidden>Jump to the latest</button><button class="obeya-close" type="button" aria-label="Close">×</button></div>` as HTMLElement;
    const log = html`<pre class="obeya-session-log" aria-busy="true" tabindex="0"></pre>` as HTMLElement;
    return { head, log, note: html`<p class="obeya-pv-note">${NEVER_PULLED + " This view only reads it."}</p>` as HTMLElement };
  });
  const { head, log } = parts;
  const state = head.querySelector(".obeya-sheet-meta") as HTMLElement;
  const latest = head.querySelector(".obeya-btn") as HTMLButtonElement;
  dlg.append(head, log, parts.note);
  d.body.append(dlg);
  let next: number | null = null;
  let run = "";
  let follow = true;
  let open = true;
  let timer: ReturnType<typeof setTimeout> | null = null;
  log.addEventListener("scroll", () => {
    follow = log.scrollHeight - log.scrollTop - log.clientHeight < 24;
    latest.hidden = follow;
  });
  onPress(latest, () => {
    follow = true;
    latest.hidden = true;
    log.scrollTop = log.scrollHeight;
  });
  const shut = (): void => {
    if (dlg.open) dlg.close();
  };
  onPress(head.querySelector(".obeya-close") as HTMLButtonElement, shut);
  dlg.addEventListener("click", (e) => {
    if (e.target === dlg) shut();
  });
  dlg.addEventListener("close", () => {
    open = false;
    if (timer) clearTimeout(timer);
    dlg.remove();
  });
  const read = async (): Promise<void> => {
    if (!open) return;
    const a = await ctx.source.get("/t/" + n + "/session" + (next === null ? "" : "?offset=" + next));
    if (!open) return;
    log.removeAttribute("aria-busy");
    const b = a.ok ? readPiece(a.body) : null;
    if (!b) {
      state.textContent = a.status === 404 ? "This ticket is not open here." : DOWN;
      return;
    }
    if (!b.run) {
      state.textContent = "Nothing is being worked on for #" + n + " now.";
      return;
    }
    // A new run started: its console starts afresh, from its latest piece.
    if (run && b.run !== run && next !== null) {
      run = b.run;
      next = null;
      log.textContent = "";
      return read();
    }
    run = b.run;
    if (b.text) {
      log.append(d.createTextNode(b.text));
      if ((log.textContent ?? "").length > KEEP) log.textContent = (log.textContent ?? "").slice(-KEEP);
      if (follow) log.scrollTop = log.scrollHeight;
    }
    next = b.next ?? next;
    state.textContent = b.live ? "Live: the work goes on while you read." : "The work has ended. This is its last session.";
    if (b.live && w) timer = setTimeout(() => void read(), EVERY);
  };
  dlg.showModal();
  void read();
}

/**
 * The chat's progress: the compact line of a ticket's chat, then the
 * band and the lines that say what cannot be read; none for an epic or a
 * chat with no ticket.
 */
export function mountProgress(ctx: ViewCtx): void {
  const box = ctx.document.getElementById("obeya-progress");
  if (!box) return;
  const world = useWorld(ctx);
  const draw = (): Node[] | null => {
    const s = world.now;
    const n = s.n;
    const row = world.row(n);
    const epic = (s.chat && (s.chat.kind === "epic" || s.chat.joined)) || !!(row && row.isEpic);
    const ticket = s.chat ? s.chat.kind !== "wizard" || n !== null : s.route.chat?.n !== undefined;
    if (n === null || epic || !ticket || (!s.view && !row)) {
      box.hidden = true;
      return null;
    }
    box.hidden = false;
    const v = s.view;
    const stage = stageOf(v, row);
    const node = progressNode(stagesOf(v, stage, false), null, false, () => world.go({ ...world.now.route, view: "ticket" }, "push"), Date.now());
    const extras = html`<div class="obeya-t-actions"></div>` as HTMLElement;
    if (frozenOf(v, row)) extras.append(frozenBand(ctx, n, stage, "here"));
    if (v && v.changesUnread) extras.append(pendingLine(PULLS_UNREAD));
    extras.hidden = !extras.children.length;
    return [node, extras];
  };
  createRoot(() => {
    insert(box, () => {
      world.seen();
      return draw();
    });
  });
}
