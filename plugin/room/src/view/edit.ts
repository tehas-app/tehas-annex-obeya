// The change card (D6) and the point a press adds (U7b): what the helper
// proposes for a ticket's text, shown in its line before anything is
// written. The annex makes every change, on a press of the person's; the
// view draws what the line carries and nothing more (hard rule 4).
//
// A line's `adds` is a point agreed in the chat, shown word for word under
// "Agreed in the chat" before Add to the ticket is pressed. A line's `edit`
// is the ticket's whole text with the change, marked line by line: the
// lines taken out, the lines put in, and the lines that stay folded away.
// Its head says where it stands (open, made, replaced by a later proposal,
// or refused as stale), and only an open one offers its presses. While the
// ticket or its epic is frozen, Change the ticket is off and says why, as
// the annex would refuse it then; Change it stays, because a change typed
// now is kept for when the work is done.
//
// The chat draws the lines (U6). This part draws through the chat's seam
// for a line's field (linePart), looked up by name at run time, never
// imported, and a chat without that seam is said, never silent.
// Everything it starts ends with its mount: the watch on the chat's
// drawing, the read of the tickets, and the timer that reads them again.
import type { ChatLine } from "./chat.js";
import type { Answer, ViewCtx } from "./types.js";
import { createEffect, createRoot, createSignal, html } from "./solid.js";

// ---- Pure parts (no DOM, no clock, no network) ----

/** A run of lines the change keeps, takes out or puts in. */
export interface Run {
  kind: "same" | "out" | "in";
  lines: string[];
}

/** Past this many line pairs the text is shown as all out, then all in. */
const MOST = 250000;

/**
 * The runs of lines from `was` to `now`, by the longest run they share
 * (1.x edit.model lines()).
 * @param {string} was @param {string} now
 */
export function editRuns(was: string, now: string): Run[] {
  const a = was.split("\n");
  const b = now.split("\n");
  const n = a.length;
  const m = b.length;
  const ops: [Run["kind"], string][] = [];
  if (n * m > MOST) {
    for (const l of a) ops.push(["out", l]);
    for (const l of b) ops.push(["in", l]);
  } else {
    const t: number[][] = Array.from({ length: n + 1 }, () => new Array<number>(m + 1).fill(0));
    const at = (i: number, j: number): number => (t[i] as number[])[j] as number;
    for (let i = n - 1; i >= 0; i--) {
      for (let j = m - 1; j >= 0; j--) (t[i] as number[])[j] = a[i] === b[j] ? at(i + 1, j + 1) + 1 : Math.max(at(i + 1, j), at(i, j + 1));
    }
    let i = 0;
    let j = 0;
    while (i < n || j < m) {
      if (i < n && j < m && a[i] === b[j]) {
        ops.push(["same", a[i] as string]);
        i++;
        j++;
      } else if (j < m && (i >= n || at(i, j + 1) > at(i + 1, j))) ops.push(["in", b[j++] as string]);
      else ops.push(["out", a[i++] as string]);
    }
  }
  const runs: Run[] = [];
  for (const [kind, line] of ops) {
    const last = runs[runs.length - 1];
    if (last && last.kind === kind) last.lines.push(line);
    else runs.push({ kind, lines: [line] });
  }
  return runs;
}

/** The card's head, by where the change stands. @param {number} n @param {string} state */
export function headOf(n: number, state: string): string {
  return state === "made"
    ? "Changed"
    : state === "replaced"
      ? "Replaced by a later proposal"
      : state === "stale"
        ? "Not changed: #" + n + "'s text changed since this was proposed"
        : "Proposed change to #" + n + " · not changed yet";
}

/**
 * Why ticket `n`'s text is not changed now, as the annex says it
 * (decide::text::text_frozen), from the stage of a frozen ticket.
 * @param {number} n @param {string} stage
 */
export function textFrozen(n: number, stage: string): string {
  const why = stage === "plan" ? "its blueprint is drawn" : stage === "build" ? "it is being built" : "its epic is being worked on";
  return "#" + n + " is frozen while " + why + ", so its text stays as it is until that ends.";
}

/** A ticket as the list gives it, the fields read here. */
interface TicketFrozen {
  n: number;
  stage?: string | null;
  frozen?: boolean;
}

/**
 * Why each frozen ticket's text stays, by number, from the list as the
 * annex last gave it. A list that does not read gives nothing: a press
 * is never turned off on a guess (hard rule 4).
 * @param {unknown} body
 */
export function frozenWhy(body: unknown): Map<number, string> {
  const out = new Map<number, string>();
  const rows = body && typeof body === "object" ? (body as { tickets?: unknown }).tickets : undefined;
  if (!Array.isArray(rows)) return out;
  for (const r of rows as TicketFrozen[]) {
    if (r && typeof r.n === "number" && r.frozen === true) out.set(r.n, textFrozen(r.n, typeof r.stage === "string" ? r.stage : ""));
  }
  return out;
}

/**
 * What a plugin that shaped a line is said as, from the annex's labels
 * (D14), joined as the annex joins them; null when none shaped it.
 * @param {unknown} labels
 */
export function shapedOf(labels: unknown): string | null {
  if (!Array.isArray(labels)) return null;
  const named = labels.filter((l): l is string => typeof l === "string" && l.trim() !== "");
  return named.length ? "Shaped with " + named.join(", ") : null;
}

/** A change as a line carries it. */
export interface EditCard {
  n: number;
  titleWas: string;
  title: string;
  was: string;
  body: string;
  state: string;
  /** What shaped it, said; absent or null when nothing did. */
  shaped?: string | null;
}

/** A point a press adds, as a line carries it. */
export interface AddsCard {
  n: number;
  point: string;
  /** What shaped it, said; absent or null when nothing did. */
  shaped?: string | null;
}

/** A line's change, when it reads whole; else null, and the line is drawn as its text. @param {unknown} e */
export function editOf(e: unknown): EditCard | null {
  if (!e || typeof e !== "object") return null;
  const x = e as Record<string, unknown>;
  const s = (k: string): string | null => (typeof x[k] === "string" ? (x[k] as string) : null);
  if (typeof x.n !== "number" || !Number.isInteger(x.n) || x.n <= 0) return null;
  const title = s("title");
  const was = s("was");
  const body = s("body");
  const state = s("state");
  if (title === null || was === null || body === null || state === null) return null;
  return { n: x.n, titleWas: s("titleWas") ?? title, title, was, body, state, shaped: shapedOf(x.shaped) };
}

/** A point a press adds, when it reads whole. @param {unknown} a */
export function addsOf(a: unknown): AddsCard | null {
  if (!a || typeof a !== "object") return null;
  const x = a as Record<string, unknown>;
  return typeof x.n === "number" && Number.isInteger(x.n) && x.n > 0 && typeof x.point === "string" && x.point ? { n: x.n, point: x.point, shaped: shapedOf(x.shaped) } : null;
}

/** The heading the points go under in a ticket's text. */
export const AGREED = "Agreed in the chat";
/** What Change it puts in the box, to start a request anew. */
export const CHANGE_ASK = "Change the ticket: ";
/** The press that makes the change, as the annex names it. */
export const CHANGE_PRESS = "Change the ticket";
/** Said when the chat offers no seam for this part. */
export const EDIT_ABSENT = "The change card is not there.";

// ---- Drawing ----

/** A point a press adds, word for word, before the press, under what shaped it. @param {AddsCard} a */
export function addsCard(a: AddsCard): HTMLElement {
  const card = html`<div class="obeya-md obeya-adds"><p>${"Adds to #" + a.n + "'s text, under “" + AGREED + "”:"}</p><blockquote>${a.point}</blockquote></div>` as HTMLElement;
  if (a.shaped) card.prepend(html`<p class="obeya-shaped">${a.shaped}</p>` as Node);
  return card;
}

/** The states a change stands in, as the annex names them: only these give the card a look of its own. */
const STATES = new Set(["open", "made", "replaced", "stale"]);

/** One line of the card, a space for an empty one so it keeps its height. @param {string} l */
const shown = (l: string): string => l || " ";

/**
 * The change card: the ticket's title and text with the change marked,
 * the lines that stay folded away when more than two run together, and
 * Change it while the change is open.
 * @param {EditCard} e @param {() => void} again what Change it does
 */
export function editCard(e: EditCard, again: () => void): HTMLElement {
  const lines = html`<div class="obeya-edit-lines"></div>` as HTMLElement;
  for (const r of editRuns(e.was, e.body)) {
    if (r.kind === "out") for (const l of r.lines) lines.append(html`<del class="obeya-edit-out">${shown(l)}</del>` as Node);
    else if (r.kind === "in") for (const l of r.lines) lines.append(html`<ins class="obeya-edit-in">${shown(l)}</ins>` as Node);
    else if (r.lines.length <= 2) for (const l of r.lines) lines.append(html`<div class="obeya-edit-kept">${shown(l)}</div>` as Node);
    else {
      const fold = html`<details class="obeya-edit-same"><summary>${r.lines.length + " lines unchanged"}</summary></details>` as HTMLElement;
      for (const l of r.lines) fold.append(html`<div>${shown(l)}</div>` as Node);
      lines.append(fold);
    }
  }
  const title =
    e.title !== e.titleWas
      ? html`<h3><del class="obeya-edit-out">${e.titleWas}</del> <ins class="obeya-edit-in">${e.title}</ins></h3>`
      : html`<h3>${e.title}</h3>`;
  const body = html`<div class="obeya-edit-body"></div>` as HTMLElement;
  body.append(title as Node, lines);
  const look = "obeya-edit" + (STATES.has(e.state) ? " obeya-edit-" + e.state : "");
  const head = headOf(e.n, e.state) + (e.shaped ? " · " + e.shaped : "");
  const card = html`<div class=${look}><div class="obeya-edit-head">${head}</div></div>` as HTMLElement;
  cardTicket.set(card, { n: e.n, open: e.state === "open" });
  card.append(body);
  if (e.state === "open") {
    const b = html`<button class="obeya-btn" type="button">Change it</button>` as HTMLButtonElement;
    b.addEventListener("click", again);
    const foot = html`<div class="obeya-edit-foot"></div>` as HTMLElement;
    foot.append(b);
    card.append(foot);
  }
  return card;
}

/** The ticket each drawn card is about, and whether its change is still open. */
const cardTicket = new WeakMap<Element, { n: number; open: boolean }>();

/** Whether `card` is a change still open, as this part drew it. @param {Element} card */
const isOpen = (card: Element): boolean => !!cardTicket.get(card)?.open;
/**
 * The presses this part turned off because their ticket was frozen, and
 * only while they stay unpressed: a press on their row forgets them, so a
 * row the chat greyed after a press is never turned on again here.
 */
const offByFrozen = new WeakSet<HTMLButtonElement>();
/** The rows whose presses this part watches, so a press on one forgets what it turned off; their listeners end with the part. */
const watched = new Map<HTMLElement, (e: Event) => void>();

/** The chat's answers row drawn after the line that holds `card`, if any. @param {Element} card */
function answersOf(card: Element): HTMLElement | null {
  const line = card.closest(".obeya-say");
  const next = line ? line.nextElementSibling : null;
  return next && next.classList.contains("obeya-choices") ? (next as HTMLElement) : null;
}

/**
 * Sets the chat's answers to what each card says: a change no longer open
 * offers no press at all, and an open one whose ticket is frozen has
 * Change the ticket off, saying why. A press already made or on its way
 * is left as it is, and only a press this part turned off from on is
 * turned on again.
 * @param {ParentNode} root @param {Map<number, string>} frozen
 */
export function settle(root: ParentNode, frozen: Map<number, string>): void {
  // A row the chat took off the page is no longer watched, so it is not kept.
  for (const [row, pressed] of watched) {
    if (row.isConnected) continue;
    row.removeEventListener("click", pressed, true);
    watched.delete(row);
  }
  for (const card of root.querySelectorAll(".obeya-edit")) {
    const row = answersOf(card);
    if (!row) continue;
    if (!isOpen(card)) {
      if (row.firstChild) row.replaceChildren();
      row.hidden = true;
      continue;
    }
    if (!watched.has(row)) {
      // A press on the row: the chat greys it now, and only the chat may turn
      // it on. A click that presses nothing forgets nothing.
      const pressed = (e: Event): void => {
        const t = e.target as Element | null;
        const b = t && typeof t.closest === "function" ? (t.closest("button") as HTMLButtonElement | null) : null;
        if (!b || b.disabled || !row.contains(b)) return;
        for (const x of row.querySelectorAll("button")) offByFrozen.delete(x);
      };
      watched.set(row, pressed);
      row.addEventListener("click", pressed, true);
    }
    if (row.querySelector(".obeya-chosen, [aria-busy]")) continue;
    const go = [...row.querySelectorAll("button")].find((b) => b.textContent === CHANGE_PRESS);
    if (!go) continue;
    const n = cardTicket.get(card)?.n;
    const why = n === undefined ? undefined : frozen.get(n);
    if (why) {
      if (go.disabled && !offByFrozen.has(go)) continue;
      go.disabled = true;
      go.title = why;
      offByFrozen.add(go);
    } else if (offByFrozen.has(go)) {
      go.disabled = false;
      go.removeAttribute("title");
      offByFrozen.delete(go);
    }
  }
}

// ---- The mount ----

/** How often the tickets are read again while an open change is shown. */
const EVERY_MS = 1500;

/** The mount drawn last, ended before the part is mounted again. */
let unmount: (() => void) | null = null;

/** Ends the part as mounted last: its watch, its reads and its timer. */
export function unmountEdit(): void {
  if (unmount) unmount();
  unmount = null;
  for (const [row, pressed] of watched) row.removeEventListener("click", pressed, true);
  watched.clear();
}

/** The chat's seam this part draws through, found by name. */
interface ChatSeams {
  linePart: (field: string, draw: (line: ChatLine) => Node | null) => void;
}

/** The chat's seam, or null when it has none: looked up at run time, never imported. */
async function chatSeams(): Promise<ChatSeams | null> {
  try {
    const m = (await import("./chat.js")) as Record<string, unknown>;
    return typeof m.linePart === "function" ? (m as unknown as ChatSeams) : null;
  } catch {
    return null;
  }
}

/** The change card and the points: drawn in the chat's lines, through its seam. */
export function mountEdit(ctx: ViewCtx): void {
  unmountEdit();
  const d = ctx.document;
  const w = d.defaultView;
  let live = true;
  let timer: number | null = null;
  let watch: MutationObserver | null = null;
  const end = (): void => {
    if (unmount === stop) unmountEdit();
  };
  let stop: (() => void) | null = null;
  createRoot((dispose) => {
    const [frozen, setFrozen] = createSignal<Map<number, string>>(new Map());
    let reading = false;
    const stream = (): HTMLElement | null => d.getElementById("obeya-stream");
    const openCards = (): boolean => [...(stream()?.querySelectorAll(".obeya-edit") ?? [])].some(isOpen);
    // The tickets are read again while an open change is on screen, so a
    // press turns off once its ticket is frozen; it stops when none is.
    const read = async (): Promise<void> => {
      if (!live || reading || !ctx.source) return;
      reading = true;
      let a: Answer | null = null;
      try {
        a = await ctx.source.get("/tickets");
      } catch {
        a = null;
      }
      reading = false;
      if (!live) return;
      if (a && a.ok) setFrozen(frozenWhy(a.body));
      plan();
    };
    // The page's own timer, so a page that is gone ends it with itself.
    const plan = (): void => {
      if (!live || timer !== null || !w || !openCards()) return;
      timer = w.setTimeout(() => {
        timer = null;
        if (!d.defaultView) return end();
        void read();
      }, EVERY_MS);
    };
    const look = (): void => {
      const s = stream();
      if (!live || !s) return;
      settle(s, frozen());
      if (openCards() && timer === null && !reading) void read();
    };
    createEffect(
      () => frozen(),
      () => look(),
    );
    const s = stream();
    if (s && w && typeof w.MutationObserver === "function") {
      watch = new w.MutationObserver(look);
      watch.observe(s, { childList: true, subtree: true });
    }
    unmount = () => {
      live = false;
      if (timer !== null && w) w.clearTimeout(timer);
      timer = null;
      if (watch) watch.disconnect();
      watch = null;
      dispose();
    };
    stop = unmount;
  });
  const again = (): void => {
    const box = d.getElementById("obeya-box") as HTMLTextAreaElement | null;
    if (!live || !box) return;
    box.value = CHANGE_ASK;
    // Said as typing, so the composer fits the box to it and updates its suggestions.
    if (w) box.dispatchEvent(new w.Event("input", { bubbles: true }));
    box.focus();
  };
  void chatSeams().then((chat) => {
    if (!live) return;
    if (!chat) {
      ctx.toast(EDIT_ABSENT);
      console.error("edit: the chat offers no linePart");
      return;
    }
    chat.linePart("adds", (l) => {
      const a = live ? addsOf(l.adds) : null;
      return a ? addsCard(a) : null;
    });
    chat.linePart("edit", (l) => {
      const e = live ? editOf(l.edit) : null;
      return e ? editCard(e, again) : null;
    });
  });
}
