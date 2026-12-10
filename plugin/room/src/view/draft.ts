// The wizard's draft and filing, and the turns a plugin shaped (U7a). The
// wizard itself is the annex's: its questions and choices are lines of the
// chat, drawn by the chat (U6). What this part draws is the draft card a
// helper's line carries: the ticket before it is filed, its split into
// sub-tickets with each one ticked on or off, and the presses that file it,
// keep it or change it. A turn a plugin shaped (D14) shows its links as the
// text written, and a draft it shaped names it in the card's head.
//
// The card draws what the annex last gave (hard rule 4): a tick or a split
// is shown at once and sent, and the chat is read again after every answer,
// so the card is drawn again from the annex's draft. Filing is one press:
// the press shows it is filing from the moment it is pressed, and is never
// sent again on this page unless the annex refused it.
//
// The chat's seams (linePart, chatNow, reloadChat, readWorld, useChat) are
// looked up by name in the chat's file when the part mounts, never imported
// statically; a missing seam is said, never silent. Nothing this part
// starts outlives it: unmountDraft ends its root, and an answer that comes
// after it is gone touches nothing.
import type { Answer, Source, ViewCtx } from "./types.js";
import { createEffect, createRoot, createSignal, flush, html, untrack } from "./solid.js";
import { pageStore } from "./state.js";
import { md } from "./md.js";
import { DOWN } from "./text.js";

// ---- The shapes the annex answers ----

/** One sub-ticket of a draft. */
export interface DraftSub {
  title: string;
  body: string;
  on: boolean;
}

/** A draft as a line carries it (the annex's stored draft), read whole. */
export interface Draft {
  kind: string;
  title: string;
  body: string;
  epic: number | null;
  split: boolean;
  subs: DraftSub[];
  filed: unknown;
  shaped: string | null;
}

/** What the card shows of a draft, with the person's ticks not yet answered. */
export interface Card {
  problem: boolean;
  title: string;
  body: string;
  left: string;
  head: string;
  split: boolean;
  subs: DraftSub[];
  on: number;
  file: string;
  splitHead: string;
  toggle: string;
  why: string;
  links: boolean;
}

/** The person's own split and ticks, shown while they are sent. */
export interface Ticks {
  split: boolean;
  subs: boolean[];
}

/** The line a draft rides on, the fields this part reads. */
interface Line {
  seq: number;
  who: string;
  text: string;
  draft?: unknown;
  shaped?: unknown;
  [field: string]: unknown;
}

/** The chat on screen, the fields this part reads. */
interface ChatOnScreen {
  cid: string;
  version: number;
  draft?: unknown;
}

// ---- Pure parts (no DOM, no clock, no network) ----

/** What the card says when its draft does not read: never a guess at it. */
export const UNREAD = "This draft could not be read.";
/** What the page says when the chat offers no place to draw a draft in. */
export const CARD_ABSENT = "The draft card is not there.";
/** What the page says when the chat offers no way to read it again or follow it. */
export const CARD_UNFOLLOWED = "The draft card may not follow the chat.";
/** The press's title where the person may not file. */
export const NO_FILING = "You cannot file tickets in this factory.";
/** What the page says when a press finds the draft is not the one the person saw. */
export const DRAFT_MOVED = "This draft is not the one you saw. Look at it again.";
/** What Change it puts in the box. */
export const CHANGE_ASK = "Change the ticket: ";

/** Whether a draft is a problem rather than an idea. @param {{ kind: string }} d */
export const isProblem = (d: { kind: string }): boolean => d.kind === "problem";

/**
 * The issues a draft files, as its press names them: sub-tickets that join
 * an epic have no parent of their own, so only they are counted.
 * @param {number | null} epic @param {number} on the sub-tickets ticked on, none when kept as one
 */
export function fileLabel(epic: number | null, on: number): string {
  const n = on + (on && epic ? 0 : 1);
  return n > 1 ? "File " + n + " tickets" : "File the ticket";
}

/** "Shaped with <labels>" for what a plugin shaped (D14), or null. @param {unknown} labels */
export function shapedWith(labels: unknown): string | null {
  if (!Array.isArray(labels)) return null;
  const words = labels.filter((x): x is string => typeof x === "string" && x !== "");
  return words.length ? "Shaped with " + words.join(", ") : null;
}

const isText = (x: unknown): x is string => typeof x === "string";

/**
 * A line's draft, read whole, or null when any part of it does not read as
 * the annex sends it: a draft is never drawn from part of it.
 * @param {unknown} x
 */
export function readDraft(x: unknown): Draft | null {
  if (!x || typeof x !== "object") return null;
  const d = x as Record<string, unknown>;
  if (!isText(d.kind) || !isText(d.title) || !isText(d.body) || typeof d.split !== "boolean" || !Array.isArray(d.subs)) return null;
  const epic = d.epic === null || d.epic === undefined ? null : d.epic;
  if (epic !== null && !(typeof epic === "number" && Number.isInteger(epic) && epic > 0)) return null;
  const subs: DraftSub[] = [];
  for (const s of d.subs as unknown[]) {
    if (!s || typeof s !== "object") return null;
    const r = s as Record<string, unknown>;
    if (!isText(r.title) || typeof r.on !== "boolean" || (r.body !== undefined && !isText(r.body))) return null;
    subs.push({ title: r.title, body: isText(r.body) ? r.body : "", on: r.on });
  }
  const shaped = d.shaped && typeof d.shaped === "object" ? shapedWith((d.shaped as { labels?: unknown }).labels) : null;
  return { kind: d.kind, title: d.title, body: d.body, epic, split: d.split && subs.length > 0, subs, filed: d.filed ?? null, shaped };
}

/**
 * What the card shows of draft `d`, asked by `login`, with the person's own
 * split and ticks laid over it while they are sent.
 * @param {Draft} d @param {string} login @param {Ticks | null} [mine]
 */
export function cardOf(d: Draft, login: string, mine: Ticks | null = null): Card {
  const split = mine ? mine.split && d.subs.length > 0 : d.split;
  const subs = d.subs.map((s, i) => {
    const own = mine ? mine.subs[i] : undefined;
    return { ...s, on: typeof own === "boolean" ? own : s.on };
  });
  const on = split ? subs.filter((s) => s.on).length : 0;
  const problem = isProblem(d);
  return {
    problem,
    title: d.title,
    body: d.body,
    left: d.epic ? "  part of #" + d.epic : "",
    head: (login ? "Asked by @" + login + " · not filed yet" : "Not filed yet") + (d.shaped ? " · " + d.shaped : ""),
    split,
    subs,
    on,
    file: fileLabel(d.epic, on),
    splitHead: split ? "Split into " + on + " sub-ticket" + (on === 1 ? "" : "s") : "Kept as one ticket",
    toggle: split ? "Keep it as one ticket" : "Split it again",
    why: "Each one is small enough to build and review on its own. They are filed under " + (d.epic ? "epic #" + d.epic : "this ticket") + ", in this order.",
    links: !d.shaped,
  };
}

/**
 * The draft as the person sees it: draft `d` with their own split and ticks
 * laid over it, as the annex stores a tick it takes.
 * @param {Draft} d @param {Ticks | null} mine
 */
export function seenDraft(d: Draft, mine: Ticks | null): Draft {
  if (!mine) return d;
  const subs = d.subs.map((s, i) => ({ ...s, on: typeof mine.subs[i] === "boolean" ? mine.subs[i] : s.on }));
  return { ...d, split: mine.split && subs.length > 0, subs };
}

/** Whether two drafts are the same draft, field by field. @param {Draft | null} a @param {Draft | null} b */
export const sameDraft = (a: Draft | null, b: Draft | null): boolean => !!a && !!b && JSON.stringify(a) === JSON.stringify(b);

/**
 * Whether the card of line `seq` is the one to show: the chat's last line
 * with a draft, in a chat whose draft is open. A chat that does not say how
 * its draft stands shows the card its line carries.
 * @param {number} seq @param {{ draft?: unknown } | null} chat @param {readonly { seq: number, draft?: unknown }[]} lines
 */
export function cardShown(seq: number, chat: { draft?: unknown } | null, lines: readonly { seq: number; draft?: unknown }[]): boolean {
  if (!chat) return false;
  if (chat.draft !== undefined && chat.draft !== "open") return false;
  const last = lines.reduce((m, l) => (l.draft != null && typeof l.seq === "number" ? Math.max(m, l.seq) : m), -Infinity);
  return seq === last;
}

/** A markdown link a plugin's turn wrote, as the text it was written. @param {string} text @param {string} href */
export const linkText = (text: string, href: string): string => "[" + text + "](" + href + ")";

/** The path of chat `cid`'s draft, and what follows it. @param {string} cid @param {string} [tail] */
export const draftPath = (cid: string, tail = ""): string => "/chats/" + encodeURIComponent(cid) + "/draft" + tail;

/** The annex's own words of a refusal, or the unread sentence. @param {Answer} a */
export function refusalOf(a: Answer): string {
  const b = a.body as { error?: unknown } | null;
  return a.status !== 0 && b && typeof b.error === "string" && b.error ? b.error : DOWN;
}

/** Whether an answer leaves open that the annex acted: none came, or a gateway failed. @param {Answer} a */
export const mayHaveActed = (a: Answer): boolean => !a.ok && (a.status === 0 || a.status >= 500);

/**
 * One call about a chat's draft, with the chat's version: a version the
 * annex calls stale is sent once more with the version it names, unless
 * the call is to be sent `once`. Filing and keeping are: the annex's
 * version check refuses a draft the person has not seen, so pressSeen and
 * pressDraft read the chat again and send them again only while it shows
 * the draft the person saw.
 * @param {Source} source @param {string} method @param {string} path @param {Record<string, unknown>} body @param {number} version @param {boolean} [once]
 */
export async function draftCall(source: Source, method: string, path: string, body: Record<string, unknown>, version: number, once = false): Promise<Answer> {
  let v = version;
  let a: Answer = { ok: false, status: 0, body: null };
  for (let i = 0; i < (once ? 1 : 2); i++) {
    a = await source.request(method, path, JSON.stringify({ ...body, version: v }));
    const b = (a.body ?? null) as { stale?: boolean; version?: number } | null;
    if (!a.ok && i === 0 && a.status === 409 && b && b.stale && typeof b.version === "number") {
      v = b.version;
      continue;
    }
    break;
  }
  return a;
}

// ---- The part's state ----

/** Which chats' drafts are being filed or kept: the presses that are out. */
export interface DraftState {
  filing: string[];
  keeping: string[];
}

/** The draft's page store (the kit's): the presses out, read reactively. */
export const useDraft = pageStore("draft", {
  state: (): DraftState => ({ filing: [], keeping: [] }),
  actions: (set) => ({
    /** Marks chat `cid`'s press `what` as out, or as answered. @param {"filing" | "keeping"} what @param {string} cid @param {boolean} out */
    mark(what: "filing" | "keeping", cid: string, out: boolean): void {
      set((s) => {
        const was = s[what].filter((x) => x !== cid);
        s[what] = out ? [...was, cid] : was;
      });
    },
    /** Forgets every press, as for a page mounted anew. */
    clear(): void {
      set((s) => {
        s.filing = [];
        s.keeping = [];
      });
    },
  }),
});

/** The chat's seams this part draws through, as the chat's file exports them. */
export interface ChatSeams {
  linePart(field: string, draw: (line: Line) => Node | null): void;
  chatNow(): { chat: ChatOnScreen | null; lines: readonly Line[]; busy: boolean };
  reloadChat(): Promise<void>;
  readWorld(): Promise<void>;
  useChat(): { state: { rev: number } };
}

const SEAMS = ["linePart", "chatNow", "reloadChat", "readWorld", "useChat"] as const;

/** Finds the chat's seams by name in what `load` gives; a missing one is left out. @param {() => Promise<unknown>} load */
export async function findSeams(load: () => Promise<unknown>): Promise<Partial<ChatSeams>> {
  const out: Partial<ChatSeams> = {};
  try {
    const m = (await load()) as Record<string, unknown>;
    for (const name of SEAMS) if (typeof m[name] === "function") Object.assign(out, { [name]: m[name] });
  } catch (e) {
    console.error("the chat's seams would not load", e);
  }
  return out;
}

/** A card drawn, with what it was drawn from and the person's own ticks. */
interface Drawn {
  node: HTMLElement;
  cid: string;
  seq: number;
  draft: Draft;
  mine: Ticks | null;
  done: "filed" | "kept" | null;
  update(): void;
}

/** The part mounted now: its turn, its context and seams, its cards, its sends. */
interface Mounted {
  turn: number;
  ctx: ViewCtx;
  seams: Partial<ChatSeams>;
  cards: Map<string, Drawn>;
  sends: Map<string, Promise<void>>;
  owed: Map<string, number>;
  taken: Map<string, Ticks>;
  dispose: () => void;
}

let turn = 0;
let now: Mounted | null = null;

/** Whether the mount of turn `t` is still the page's. @param {number} t */
const alive = (t: number): boolean => !!now && now.turn === t;

/** Ends the part: its root, its cards, and every answer still out, which then touches nothing. */
export function unmountDraft(): void {
  const m = now;
  now = null;
  turn++;
  if (!m) return;
  m.cards.clear();
  m.sends.clear();
  m.owed.clear();
  m.taken.clear();
  m.dispose();
  useDraft().actions.clear();
}

// ---- Drawing ----

/** Markdown as a block, escaped by md(); its links as the text written when a plugin shaped it. @param {Document} d @param {string} text @param {boolean} links */
function mdBlock(d: Document, text: string, links: boolean): HTMLElement {
  const box = html`<div class="obeya-md"></div>` as HTMLElement;
  box.innerHTML = md(text);
  if (!links) linksAsText(d, box);
  return box;
}

/**
 * The markdown links under `root`, written back as their text and address.
 * The link's own nodes stay between the brackets, so its marks still show.
 * @param {Document} d @param {Element} root
 */
function linksAsText(d: Document, root: Element): void {
  for (const a of root.querySelectorAll('a[target="_blank"]')) {
    const [open, close] = ["[", "](" + (a.getAttribute("href") ?? "") + ")"];
    a.replaceWith(d.createTextNode(open), ...a.childNodes, d.createTextNode(close));
  }
}

/** A plain button of the card. @param {string} cls @param {string} label */
const button = (cls: string, label: string): HTMLButtonElement => html`<button class=${cls} type="button">${label}</button>` as HTMLButtonElement;

/**
 * The card of the draft on line `l`, in the chat on screen. A draft filed
 * is drawn no more: the note and the helper say what was filed.
 * @param {Mounted} m @param {Line} l
 */
function drawCard(m: Mounted, l: Line): Node | null {
  const d = m.ctx.document;
  const seams = m.seams;
  const chat = seams.chatNow ? seams.chatNow().chat : null;
  if (!chat) return null;
  const draft = readDraft(l.draft);
  if (!draft) return html`<p>${UNREAD}</p>` as Node;
  if (draft.filed != null) return null;
  const key = chat.cid + ":" + l.seq;
  const was = m.cards.get(key);
  const card = html`<div class="obeya-draft"></div>` as HTMLElement;
  const it: Drawn = { node: card, cid: chat.cid, seq: l.seq, draft, mine: null, done: null, update: () => undefined };
  // The person's ticks still out, and a press answered that the chat could
  // not follow, are kept over a drawing of the same draft; ticks the annex
  // took only until the chat is read at the version they named.
  if (was && sameDraft(was.draft, draft)) {
    it.mine = was.mine;
    it.done = was.done;
    dropRead(m, it);
  }

  const head = html`<div class="obeya-draft-head"></div>` as HTMLElement;
  const body = html`<div class="obeya-draft-body"></div>` as HTMLElement;
  const split = html`<div class="obeya-split"></div>` as HTMLElement;
  const foot = html`<div class="obeya-draft-foot"></div>` as HTMLElement;
  const file = button("obeya-btn obeya-primary", "");
  const change = button("obeya-btn", "Change it");
  const keep = button("obeya-btn", "Keep as draft");
  foot.append(file, change, keep);
  card.append(head, body, split, foot);

  const drawSplit = (c: Card, busy: boolean): void => {
    split.replaceChildren();
    split.hidden = !draft.subs.length;
    if (!draft.subs.length) return;
    const h = html`<div class="obeya-split-head"><b>${c.splitHead}</b></div>` as HTMLElement;
    const toggle = button("obeya-link", c.toggle);
    toggle.disabled = busy;
    toggle.addEventListener("click", () => tick(m, it, { split: !c.split, subs: c.subs.map((s) => s.on) }));
    h.append(toggle);
    split.append(h);
    if (!c.split) return;
    split.append(html`<p class="obeya-split-why">${c.why}</p>` as Node);
    const ol = html`<ol class="obeya-subs"></ol>` as HTMLElement;
    c.subs.forEach((s, i) => {
      const cb = html`<input type="checkbox" />` as HTMLInputElement;
      cb.checked = s.on;
      cb.disabled = busy;
      cb.addEventListener("change", () => tick(m, it, { split: true, subs: c.subs.map((x, k) => (k === i ? cb.checked : x.on)) }));
      const label = html`<label></label>` as HTMLElement;
      const name = d.createElement("span");
      if (!s.on) name.className = "obeya-off";
      name.textContent = s.title;
      label.append(cb, html`<span class="obeya-sub-n">${String(i + 1)}</span>` as Node, name);
      const li = html`<li></li>` as HTMLElement;
      li.append(label);
      if (s.body) {
        const more = html`<details class="obeya-sub-text"><summary>What and Done when</summary></details>` as HTMLElement;
        more.append(mdBlock(d, s.body, c.links));
        li.append(more);
      }
      ol.append(li);
    });
    split.append(ol);
  };

  // What the card shows now, read without tracking: the chat draws the
  // card inside its own drawing, which must not follow this part's store.
  it.update = (): void =>
    untrack(() => {
      const c = cardOf(draft, m.ctx.store.state.login || "", it.mine);
      const st = useDraft().state;
      const on = seams.chatNow ? seams.chatNow() : null;
      card.hidden = !on || !on.chat || on.chat.cid !== it.cid || !cardShown(it.seq, on.chat, on.lines);
      head.replaceChildren(
        html`<span><span class=${"obeya-tag " + (c.problem ? "obeya-s-stop" : "obeya-s-plan")}>${c.problem ? "Problem" : "Idea"}</span>${c.left}</span>` as Node,
        html`<span>${c.head}</span>` as Node,
      );
      const filing = st.filing.includes(it.cid);
      const can = (m.ctx.store.state as { canFile?: unknown }).canFile !== false;
      const done = it.done;
      file.textContent = filing ? "Filing…" : done === "filed" ? "Filed" : c.file;
      keep.textContent = done === "kept" ? "Kept" : "Keep as draft";
      const keeping = st.keeping.includes(it.cid);
      // One press at a time on a draft: File waits for Keep, Keep for File,
      // and the ticks and the split wait for both. A draft filed or kept
      // that the chat cannot read again offers neither, and says which.
      file.disabled = filing || keeping || !can || !!done;
      if (filing) file.setAttribute("aria-busy", "true");
      else file.removeAttribute("aria-busy");
      if (can) file.removeAttribute("title");
      else file.title = NO_FILING;
      keep.disabled = keeping || filing || !!done;
      if (keeping) keep.setAttribute("aria-busy", "true");
      else keep.removeAttribute("aria-busy");
      drawSplit(c, filing || keeping || !!done);
    });

  body.append(html`<h3>${draft.title}</h3>` as Node, mdBlock(d, draft.body, !draft.shaped));
  file.addEventListener("click", () => void fileDraft(m, it));
  keep.addEventListener("click", () => void keepDraft(m, it));
  change.addEventListener("click", () => {
    const box = d.getElementById("obeya-box") as HTMLTextAreaElement | null;
    const w = d.defaultView;
    if (!box || !w || !alive(m.turn)) return;
    box.value = CHANGE_ASK;
    box.dispatchEvent(new w.Event("input"));
    box.focus();
  });
  it.update();
  m.cards.set(key, it);
  return card;
}

/**
 * The mark a turn a plugin shaped leaves: once the chat has drawn the
 * turn's text before it, its markdown links are written back as the text
 * they were (D14). Only what is drawn before the mark beside it is the
 * turn's; a turn with no text has no links, and its mark may sit bare among
 * other lines, whose links are never touched. The mark itself shows nothing.
 * @param {Mounted} m @param {Line} l
 */
function drawShaped(m: Mounted, l: Line): Node | null {
  if (!shapedWith(l.shaped)) return null;
  const d = m.ctx.document;
  const mark = d.createComment("shaped");
  if (!l.text) return mark;
  const t = m.turn;
  queueMicrotask(() => {
    if (!alive(t)) return;
    for (let n = mark.previousSibling; n; n = n.previousSibling) if (n.nodeType === 1) linksAsText(d, n as Element);
  });
  return mark;
}

// ---- Presses ----

/**
 * The version of the chat on screen when it shows draft `seen` on the line
 * of card `it`, or null when it shows another or none.
 * @param {Mounted} m @param {Drawn} it @param {Draft} seen
 */
function seenAt(m: Mounted, it: Drawn, seen: Draft): number | null {
  const on = m.seams.chatNow ? m.seams.chatNow() : null;
  if (!on || !on.chat || on.chat.cid !== it.cid || !cardShown(it.seq, on.chat, on.lines)) return null;
  const line = on.lines.find((l) => l.seq === it.seq);
  return line && sameDraft(readDraft(line.draft), seen) ? on.chat.version : null;
}

/** The version of card `it`'s chat on screen, or null when another is. @param {Mounted} m @param {Drawn} it */
function versionOf(m: Mounted, it: Drawn): number | null {
  const chat = m.seams.chatNow ? m.seams.chatNow().chat : null;
  return chat && chat.cid === it.cid ? chat.version : null;
}

/**
 * Sends press `tail` (File or Keep as draft) for draft `seen`, the one the
 * person saw when they pressed. The ticks sent before it go first; then it
 * is sent once with the version of the chat that shows `seen`, read again
 * when the chat on screen shows another. A version the annex calls stale is
 * sent again only when the chat, read again, still shows `seen`, with the
 * version it now has: a draft changed since the person saw it is never
 * filed or kept by this press, and is said; a chat that could not be read
 * since a tick the annex took is said as a read lost. Answers null when
 * nothing was sent.
 * @param {Mounted} m @param {Drawn} it @param {Source} source @param {string} tail @param {Draft} seen
 */
async function pressSeen(m: Mounted, it: Drawn, source: Source, tail: string, seen: Draft): Promise<Answer | null> {
  await (m.sends.get(it.cid) ?? Promise.resolve());
  if (!alive(m.turn)) return null;
  let version = seenAt(m, it, seen);
  if (version === null) {
    await reread(m);
    if (!alive(m.turn)) return null;
    version = seenAt(m, it, seen);
  }
  if (version === null) {
    // A chat still read below the version a tick the annex took named was
    // not read: that is said as a read lost, not as a draft changed
    // elsewhere. A chat no longer on screen is said as a draft moved.
    const at = versionOf(m, it);
    const owed = m.owed.get(it.cid);
    m.ctx.toast(at !== null && owed !== undefined && at < owed ? DOWN : DRAFT_MOVED);
    return null;
  }
  return pressDraft(m, it, source, tail, version, seen);
}

/**
 * Sends press `tail` once, with `version`; a stale answer is sent again
 * only for draft `seen`, as pressSeen says.
 * @param {Mounted} m @param {Drawn} it @param {Source} source @param {string} tail @param {number} version @param {Draft} seen
 */
async function pressDraft(m: Mounted, it: Drawn, source: Source, tail: string, version: number, seen: Draft): Promise<Answer> {
  const a = await draftCall(source, "POST", draftPath(it.cid, tail), {}, version, true);
  const b = (a.body ?? null) as { stale?: unknown } | null;
  if (a.ok || a.status !== 409 || !b || !b.stale || !alive(m.turn)) return a;
  await reread(m);
  if (!alive(m.turn)) return a;
  const again = seenAt(m, it, seen);
  if (again === null || again === version) return a;
  return draftCall(source, "POST", draftPath(it.cid, tail), {}, again, true);
}

/** Whether chat `cid`'s draft is being filed or kept now. @param {string} cid */
function pressOut(cid: string): boolean {
  const st = useDraft().state;
  return st.filing.includes(cid) || st.keeping.includes(cid);
}

/**
 * Marks the draft of card `it` as `what` on its cards, for a chat that
 * cannot be read again to see the card go.
 * @param {Mounted} m @param {Drawn} it @param {"filed" | "kept"} what
 */
function settle(m: Mounted, it: Drawn, what: "filed" | "kept"): void {
  for (const x of new Set([it, m.cards.get(it.cid + ":" + it.seq)])) if (x && sameDraft(x.draft, it.draft)) x.done = what;
}

/**
 * Whether the chat was not read again after press answer `a` of card `it`:
 * it has no way to be read again, or is still read below the version the
 * answer named (or is no longer on screen to be read).
 * @param {Mounted} m @param {Drawn} it @param {Answer} a
 */
function unfollowed(m: Mounted, it: Drawn, a: Answer): boolean {
  if (!m.seams.reloadChat) return true;
  const named = ((a.body ?? null) as { version?: unknown } | null)?.version;
  if (typeof named !== "number") return false;
  const at = versionOf(m, it);
  return at === null || at < named;
}

/** Reads the chat again once a press is answered, while the part is still the page's. @param {Mounted} m */
async function reread(m: Mounted): Promise<void> {
  if (alive(m.turn) && m.seams.reloadChat) await m.seams.reloadChat();
}

/**
 * Whether the chat, read again after a tick the annex took, holds what the
 * annex answered: the chat of card `it` at the version the answer named,
 * or past the version `sent` when it named none. The version owed is kept
 * for the chat, so a press made before it is read says the read was lost.
 * @param {Mounted} m @param {Drawn} it @param {Answer} a @param {number} sent
 */
function readSince(m: Mounted, it: Drawn, a: Answer, sent: number): boolean {
  const named = ((a.body ?? null) as { version?: unknown } | null)?.version;
  const owed = typeof named === "number" ? named : sent + 1;
  m.owed.set(it.cid, Math.max(owed, m.owed.get(it.cid) ?? owed));
  const chat = m.seams.chatNow ? m.seams.chatNow().chat : null;
  return !!chat && chat.cid === it.cid && chat.version >= owed;
}

/**
 * The version a tick of card `it` is sent with: the chat's on screen, or
 * the one a tick the annex took named when the read after it was lost.
 * @param {Mounted} m @param {Drawn} it @param {number} shown
 */
function sendAt(m: Mounted, it: Drawn, shown: number): number {
  return Math.max(shown, m.owed.get(it.cid) ?? shown);
}

/**
 * The ticks the card of `it` draws once a tick is answered without a read
 * that holds it: the last ticks the annex took while the chat is still read
 * below the version they named, else none (the line's own draft).
 * @param {Mounted} m @param {Drawn} it
 */
function ticksTaken(m: Mounted, it: Drawn): Ticks | null {
  const at = versionOf(m, it);
  const owed = m.owed.get(it.cid);
  return at !== null && owed !== undefined && at < owed ? (m.taken.get(it.cid) ?? null) : null;
}

/**
 * A split or a tick: shown at once, then sent, one after another in each
 * chat, each with the version the last answer left. A refusal is said and
 * the card is drawn again from the annex's draft. A tick the annex took
 * stays drawn until the chat is read again with it: a read lost leaves the
 * card as the annex answered, never as it was before the tick, and a later
 * tick refused or lost goes back to the ticks the annex took.
 * @param {Mounted} m @param {Drawn} it @param {Ticks} mine
 */
function tick(m: Mounted, it: Drawn, mine: Ticks): void {
  if (!alive(m.turn)) return;
  if (pressOut(it.cid) || it.done) {
    // Not while the draft is being filed or kept, nor once it was: drawn
    // back as it was.
    it.update();
    return;
  }
  it.mine = mine;
  it.update();
  const before = m.sends.get(it.cid) ?? Promise.resolve();
  const sent = before.then(async () => {
    if (!alive(m.turn) || it.mine !== mine) return;
    const source = m.ctx.source;
    const chat = m.seams.chatNow ? m.seams.chatNow().chat : null;
    if (!source || !chat || chat.cid !== it.cid) return;
    const at = sendAt(m, it, chat.version);
    const a = await draftCall(source, "PATCH", draftPath(it.cid), { split: mine.split, subs: mine.subs }, at);
    if (!alive(m.turn)) return;
    if (a.ok) m.taken.set(it.cid, mine);
    else m.ctx.toast(refusalOf(a));
    await reread(m);
    if (!alive(m.turn)) return;
    if (a.ok && !readSince(m, it, a, at)) return;
    // Answered: the card draws the annex's draft, not the ticks laid over
    // it. A refused tick leaves the line as it was, so the chat does not
    // draw it again and the card drops the ticks itself, as does a card
    // drawn again from the same draft meanwhile; while a tick the annex
    // took is still to be read, the card draws that tick instead.
    const back = a.ok ? null : ticksTaken(m, it);
    for (const x of new Set([it, m.cards.get(it.cid + ":" + it.seq)])) {
      if (!x || x.mine !== mine) continue;
      x.mine = back;
      if (x.node.isConnected) x.update();
    }
  });
  m.sends.set(it.cid, sent);
  void sent.finally(() => {
    if (m.sends.get(it.cid) === sent) m.sends.delete(it.cid);
  });
}

/**
 * Files the draft: one press. It shows it is filing from the moment it is
 * pressed and is not offered again while its answer is out, nor while a
 * Keep as draft is out; a refusal
 * offers it again, and an answer lost, or one that may hide a filing, keeps
 * it greyed (the annex files nothing twice for the same draft).
 * @param {Mounted} m @param {Drawn} it
 */
async function fileDraft(m: Mounted, it: Drawn): Promise<void> {
  const store = useDraft();
  if (!alive(m.turn) || pressOut(it.cid)) return;
  const source = m.ctx.source;
  if (!source || !m.seams.chatNow) return;
  const seen = seenDraft(it.draft, it.mine);
  store.actions.mark("filing", it.cid, true);
  refreshCards(m);
  // The ticks sent before it are filed with it.
  const a = await pressSeen(m, it, source, "/file", seen);
  if (!alive(m.turn)) return;
  if (!a) {
    store.actions.mark("filing", it.cid, false);
    refreshCards(m);
    return;
  }
  if (!a.ok) m.ctx.toast(refusalOf(a));
  await reread(m);
  if (!alive(m.turn)) return;
  // Filed, the card goes once the chat is read again; a chat that cannot be
  // read again, or whose read after it was lost, keeps the card, which then
  // says it was filed and offers nothing more.
  if (a.ok && unfollowed(m, it, a)) settle(m, it, "filed");
  if (a.ok || !mayHaveActed(a)) store.actions.mark("filing", it.cid, false);
  refreshCards(m);
  if (a.ok && m.seams.readWorld) await m.seams.readWorld();
}

/** Keeps the draft for later, as filing is sent: the chat says so, and the card goes. @param {Mounted} m @param {Drawn} it */
async function keepDraft(m: Mounted, it: Drawn): Promise<void> {
  const store = useDraft();
  if (!alive(m.turn) || pressOut(it.cid)) return;
  const source = m.ctx.source;
  const chat = m.seams.chatNow ? m.seams.chatNow().chat : null;
  if (!source || !chat || chat.cid !== it.cid) return;
  const seen = seenDraft(it.draft, it.mine);
  store.actions.mark("keeping", it.cid, true);
  refreshCards(m);
  const a = await pressSeen(m, it, source, "/keep", seen);
  if (!alive(m.turn)) return;
  if (!a) {
    store.actions.mark("keeping", it.cid, false);
    refreshCards(m);
    return;
  }
  if (!a.ok) m.ctx.toast(refusalOf(a));
  await reread(m);
  if (!alive(m.turn)) return;
  if (a.ok && unfollowed(m, it, a)) settle(m, it, "kept");
  if (a.ok || !mayHaveActed(a)) store.actions.mark("keeping", it.cid, false);
  refreshCards(m);
}

/**
 * Drops the ticks card `it` holds once nothing is out for its chat and the
 * chat on screen was read at or past the version a tick the annex took
 * named: the card then draws the annex's draft as read, whoever changed it.
 * @param {Mounted} m @param {Drawn} it
 */
function dropRead(m: Mounted, it: Drawn): void {
  if (!it.mine || m.sends.has(it.cid)) return;
  const at = versionOf(m, it);
  const owed = m.owed.get(it.cid);
  if (at !== null && (owed === undefined || at >= owed)) it.mine = null;
}

/** Every card on the page, brought up to the chat and the presses as they now stand. @param {Mounted} m */
function refreshCards(m: Mounted): void {
  // The store's writes are batched until the next flush: the card reads them now.
  flush();
  // A card of a chat no longer on screen that the page no longer shows is
  // forgotten, so the cards kept do not grow with every chat opened.
  const on = m.seams.chatNow ? m.seams.chatNow().chat : null;
  for (const [key, it] of m.cards) {
    dropRead(m, it);
    if (it.node.isConnected) it.update();
    else if (!on || on.cid !== it.cid) m.cards.delete(key);
  }
}

// ---- Mounting ----

/**
 * Mounts the part with the chat's seams found by name in what `load`
 * gives. A missing seam is said on the page and in the console, and
 * nothing is drawn through it. Resolves once the seams are looked up.
 * @param {ViewCtx} ctx @param {() => Promise<unknown>} load
 */
export function mountDraftWith(ctx: ViewCtx, load: () => Promise<unknown>): Promise<void> {
  unmountDraft();
  const t = turn;
  const m = createRoot((dispose) => {
    const [seams, setSeams] = createSignal<Partial<ChatSeams> | null>(null);
    const mounted: Mounted = { turn: t, ctx, seams: {}, cards: new Map(), sends: new Map(), owed: new Map(), taken: new Map(), dispose };
    createEffect(
      () => {
        const s = seams();
        const st = useDraft().state;
        return [s && s.useChat ? s.useChat().state.rev : 0, st.filing.length, st.keeping.length].join(":");
      },
      () => {
        if (alive(t)) refreshCards(mounted);
      },
    );
    return { mounted, setSeams };
  });
  now = m.mounted;
  return findSeams(load).then((seams) => {
    if (!alive(t)) return;
    m.mounted.seams = seams;
    // Each seam is a law of its own: one absent is named in the console
    // and said on the page. Without linePart or chatNow nothing is drawn;
    // without the others the card is drawn but may not follow the chat.
    const missing = SEAMS.filter((k) => !seams[k]);
    if (missing.length) console.error("the chat's seams are not there: " + missing.join(", "));
    if (!seams.linePart || !seams.chatNow) {
      ctx.toast(CARD_ABSENT);
      return;
    }
    if (missing.length) ctx.toast(CARD_UNFOLLOWED);
    seams.linePart("draft", (l) => (alive(t) ? drawCard(m.mounted, l) : null));
    seams.linePart("shaped", (l) => (alive(t) ? drawShaped(m.mounted, l) : null));
    m.setSeams(seams);
  });
}

/** The draft card and the shaped turns, drawn inside the chat. @param {ViewCtx} ctx */
export function mountDraft(ctx: ViewCtx): void {
  void mountDraftWith(ctx, () => import("./chat.js"));
}
