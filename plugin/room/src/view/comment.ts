// The place to write a comment on a ticket with no chat (D54): a form of the
// ticket view's, under the comments and over the foot. The words are posted
// as the person's. Where the ticket waits for a person the same place is
// offered as the answer, and it says what a comment does there and what it
// does not.
//
// The words leave the box on one of two proofs: the annex answered the press
// that carried them, or those very words stand on the ticket, whole. An entry
// that came cut proves nothing of what lies behind the cut, so it is only told.
//
// A comment is not posted twice when its answer is lost. Each press has a
// name, kept with the words until they are posted: sent again it is the same
// press, and industry, which keeps a press by that name for half an hour once
// its end is not known, and for good once it posted, posts it once. Beside
// that, a press whose end is not known reads the ticket before it is sent
// again, and sends nothing when the words are there, or when the ticket cannot
// be read. So an answer that did not come is said as not known, never as not
// posted. Every press of that kind is kept, also while other words are
// written, for each ticket as long as the page is open, and no longer.
//
// ticket.ts places the one element, and draws the rest of its view round it.
import type { Answer } from "./types.js";
import { onSubmit } from "./forms.js";
import type { LogEntry, TicketAsk, TicketView, World } from "./topic.js";
import { readView, refusal } from "./topic.js";

/** The longest comment the box takes; the annex counts its own way and says so. */
export const COMMENT_MAX = 60000;
export const UNKNOWN = "It is not known yet whether the comment is posted, and the ticket does not show it. Your words stay here. Check and post looks for it first, so it is not posted twice.";
export const UNREAD = "The ticket cannot be read now, so it is not known whether the comment is posted. Nothing was sent. Your words stay here.";
export const LIKE = "A comment of yours on the ticket begins like this one, and only its beginning can be read here. So it is not known whether this one is posted. Your words stay here. Look at the ticket's own page, and press again only if this comment is not there.";
export const DONE = "The comment is on the ticket.";
/** What is told of a comment whose words are no longer in the box. @param {string} words */
export const landed = (words: string): string => "Your comment “" + (words.length > 60 ? words.slice(0, 60).trimEnd() + "…" : words) + "” is on the ticket.";

// ---- Pure parts (no DOM, no clock, no network) ----

/** What the place says on a ticket. */
export interface Spot {
  title: string;
  /** What a comment does there, or why none is taken now. */
  lead: string;
  off: boolean;
  /** The millwright's question the words answer, or null. */
  ask: TicketAsk | null;
}

const YOURS = "Your words are posted on the ticket as yours";

/** What the place says on the ticket as its view reads. @param {TicketView} v */
export function spotOf(v: TicketView): Spot {
  const spot = (title: string, lead: string, ask: TicketAsk | null = null): Spot => ({ title, lead, off: false, ask });
  if (v.lock) return { ...spot("Write a comment", v.lock), off: true };
  if (v.ask && v.ask.answers) return spot("Answer the millwright", YOURS + ", and the millwright takes them as the answer.", v.ask);
  if (v.question && v.replyWhy) return spot("Write a comment", YOURS + ". They do not answer the factory's question: " + v.replyWhy);
  if (v.question) return spot("Answer the factory's question", YOURS + ", and the factory reads them as the answer to its question.");
  // Only the choices of the question a stopped ticket asks start it again, so
  // what a comment does not do is said, with the press that does it.
  if (v.stateKind === "needs_person") return spot("Answer on the ticket", "It stopped and waits for a person. " + YOURS + ". A comment in your own words does not start it again" + (v.retry ? "; " + v.retry + " does." : "."));
  return spot("Write a comment", YOURS + ".");
}

const plain = (s: string): string => s.replace(/\r\n?/g, "\n").trim();

const own = (v: TicketView): LogEntry[] =>
  v.log.filter((e) => e.kind !== "opened" && e.kind !== "closed" && v.you !== "" && e.who.toLowerCase() === v.you.toLowerCase());

/** How many comments of the person's own on the ticket are `words`, read whole. @param {TicketView} v @param {string} words */
export const wholeOn = (v: TicketView, words: string): number => own(v).filter((e) => !e.more && plain(e.text) === plain(words)).length;

/** How many of them came cut and begin as `words` do. @param {TicketView} v @param {string} words */
export function likeOn(v: TicketView, words: string): number {
  const mine = plain(words);
  return own(v).filter((e) => {
    const start = e.more ? plain(e.text.replace(/…$/, "")) : "";
    return start !== "" && mine.length > start.length && mine.startsWith(start);
  }).length;
}

/** A press of a comment, by its name and its words. */
export interface Press {
  press: string;
  words: string;
  /** How many of the person's comments were these words when it was first made. */
  had: number;
  /** How many cut ones that begin as they do the person knows of. */
  like: number;
  /** Whether it was sent and its end is not known. */
  doubt: boolean;
}

/** What is kept for a ticket while its words are not posted. */
export interface Kept {
  text: string;
  said: string;
  busy: boolean;
  /** The last press, and every other whose end is not known. */
  presses: Press[];
  /** How many of the person's comments were these words when the page last knew of one: a view may be older. */
  known: Map<string, number>;
  /** The words of those that came to the ticket while others were in the box, until the person is told. */
  landed: string[];
}

export const nothingKept = (): Kept => ({ text: "", said: "", busy: false, presses: [], known: new Map(), landed: [] });

/** The press the words in the box went by, or undefined. @param {Kept} k */
export const pressOf = (k: Kept): Press | undefined => k.presses.find((p) => p.words === k.text.trim());

/** The words of `p` are on the ticket, where `count` comments are these words: `p` is over, and the words leave the box if they are in it. */
function settle(k: Kept, p: Press, count: number): void {
  if (pressOf(k) === p) Object.assign(k, { text: "", said: "" });
  else k.landed.push(p.words);
  k.presses = k.presses.filter((o) => o !== p);
  k.known.set(p.words, Math.max(count, k.known.get(p.words) ?? 0));
}

/** Each press whose end was not known and whose words the ticket shows is over, whatever is in the box. */
function settleShown(k: Kept, v: TicketView): void {
  for (const p of k.presses) {
    const count = wholeOn(v, p.words);
    if (p.doubt && count > p.had) settle(k, p, count);
  }
}

/**
 * What the ticket as `v` reads says of `p`, whose end is not known: "" when
 * its words are there, [`LIKE`] when one is there that may be it, told once
 * for each such comment, or null when it shows nothing of it.
 */
function told(p: Press, v: TicketView): string | null {
  if (wholeOn(v, p.words) > p.had) return "";
  const like = likeOn(v, p.words);
  if (like <= p.like) return null;
  p.like = like;
  return LIKE;
}

/** The ticket is shown as `v`: true when it came to show the words in the box, which then leave it. @param {Kept} k @param {TicketView} v */
export function seen(k: Kept, v: TicketView): boolean {
  if (k.busy) return false;
  const p = pressOf(k);
  settleShown(k, v);
  if (!p || !p.doubt) return false;
  if (!k.presses.includes(p)) return true;
  k.said = told(p, v) ?? k.said;
  return false;
}

/** The ways out of the page that a press takes. */
export interface Ways {
  /** The ticket as it is now, or null when it cannot be read. */
  look(): Promise<TicketView | null>;
  post(p: Press): Promise<Answer>;
}

/**
 * The words in the box are pressed, on the ticket as `v` reads: true once they
 * are on the ticket, and then they have left the box. Else `k` says why not.
 * The same words go by the press they went by, others by one named by `fresh`.
 * @param {Kept} k @param {TicketView} v @param {Ways} ways @param {() => string} fresh
 */
export async function press(k: Kept, v: TicketView, ways: Ways, fresh: () => string): Promise<boolean> {
  const words = k.text.trim();
  const p = pressOf(k) ?? { press: fresh(), words, had: Math.max(wholeOn(v, words), k.known.get(words) ?? 0), like: likeOn(v, words), doubt: false };
  Object.assign(k, { busy: true, said: "", presses: [...k.presses.filter((o) => o.doubt && o !== p), p] });
  const why = await sent(p, ways);
  k.busy = false;
  if (why) k.said = why;
  else settle(k, p, p.had + 1);
  return !why;
}

/** Sends `p`, unless its end is not known and the ticket says something of it; what to tell, "" once its words are on the ticket. */
async function sent(p: Press, ways: Ways): Promise<string> {
  const look = async (unread: string): Promise<string | null> => {
    const v = await ways.look().catch(() => null);
    return v ? told(p, v) : unread;
  };
  if (p.doubt) {
    const why = await look(UNREAD);
    if (why !== null) return why;
  }
  const came = cameOf(await ways.post(p).catch(() => ({ ok: false, status: 0, body: null })));
  if (came.how === "posted") return "";
  // A refusal is of this sending: one before it whose end is not known stays so.
  if (came.how === "refused") return came.why;
  // A question the view did not show yet: the ticket is read again, and the
  // place then says that the words are its answer.
  if (came.how === "asks") return "The millwright waits for an answer here, so your words would be taken as it. Nothing was posted. Press again to post them as the answer.";
  p.doubt = true;
  return (await look(UNKNOWN)) ?? UNKNOWN;
}

/** What came of a press. */
export type Came = { how: "posted" } | { how: "asks" } | { how: "refused"; why: string } | { how: "unknown" };

/**
 * What the annex's answer to a comment says. Only a refusal with a status of
 * its own is one; no answer, and a failure on the way, leave it not known.
 * @param {Answer} a
 */
export function cameOf(a: Answer): Came {
  if (a.ok) return { how: "posted" };
  if (a.status < 400 || a.status >= 500) return { how: "unknown" };
  const ask = (a.body as { ask?: unknown } | null)?.ask;
  return a.status === 409 && ask !== null && typeof ask === "object" ? { how: "asks" } : { how: "refused", why: refusal(a) };
}

// ---- The place ----

/** The one element ticket.ts places, and how it says which ticket it is for. */
export interface Place {
  node: HTMLFormElement;
  /** Shows the place for ticket `n` as `v` reads, or hides it while the ticket is not read. */
  show(n: number, v: TicketView | null): void;
  /** Takes it out of the page; what was typed is kept. */
  leave(): void;
}

/** A name for a press that no other has. The page is served over plain http too, which has no randomUUID. */
function named(w: Window | null): string {
  const b = new Uint8Array(16);
  (w ?? globalThis).crypto.getRandomValues(b);
  return Array.from(b, (x) => x.toString(16).padStart(2, "0")).join("");
}

/** The place for a comment, of the page `world` is of. */
export function commentPlace(world: World): Place {
  const ctx = world.ctx;
  const d = ctx.document;
  const el = <K extends keyof HTMLElementTagNameMap>(tag: K, cls: string): HTMLElementTagNameMap[K] => {
    const e = d.createElement(tag);
    if (cls) e.className = cls;
    return e;
  };
  const drafts = new Map<number, Kept>();
  const f = el("form", "obeya-comment-form");
  const title = el("label", "");
  title.id = "obeya-comment-title";
  title.htmlFor = "obeya-comment-words";
  f.setAttribute("aria-labelledby", title.id);
  const lead = el("p", "obeya-comment-lead");
  lead.id = "obeya-comment-lead";
  const question = el("p", "obeya-comment-asks");
  const options = el("div", "obeya-comment-options");
  options.setAttribute("role", "group");
  options.setAttribute("aria-label", "Its choices");
  const words = el("textarea", "obeya-comment-words");
  words.id = title.htmlFor;
  words.name = "comment";
  words.required = true;
  words.maxLength = COMMENT_MAX;
  words.rows = 2;
  words.setAttribute("aria-describedby", lead.id);
  const said = el("p", "obeya-comment-said");
  said.setAttribute("role", "alert");
  const go = el("button", "obeya-btn obeya-primary");
  go.type = "submit";
  const foot = el("div", "obeya-comment-foot");
  foot.append(said, go);
  f.append(title, lead, question, options, words, foot);

  let n = 0;
  let view: TicketView | null = null;
  const keptOf = (k: number): Kept => {
    const had = drafts.get(k);
    if (had) return had;
    const made = nothingKept();
    drafts.set(k, made);
    return made;
  };
  const text = (e: HTMLElement, s: string): void => {
    if (e.textContent !== s) e.textContent = s;
  };
  let shownOptions = "";
  const draw = (): void => {
    f.hidden = !view;
    if (!view) return;
    const k = keptOf(n);
    const spot = spotOf(view);
    text(title, spot.title);
    text(lead, spot.lead);
    text(question, spot.ask ? spot.ask.question : "");
    question.hidden = !spot.ask;
    options.hidden = !spot.ask || !spot.ask.options.length;
    const list = JSON.stringify(spot.ask ? spot.ask.options : []);
    if (list !== shownOptions) {
      shownOptions = list;
      options.replaceChildren(
        ...(spot.ask ? spot.ask.options : []).map((o) => {
          const b = el("button", "obeya-btn");
          b.type = "button";
          b.textContent = o;
          // A choice only fills the box: it is posted by the one press.
          b.addEventListener("click", () => {
            if (keptOf(n).busy) return;
            typed(o);
            words.value = o;
            words.focus();
          });
          return b;
        }),
      );
    }
    if (words.value !== k.text) words.value = k.text;
    words.readOnly = k.busy;
    text(said, k.said);
    text(go, k.busy ? "Posting…" : pressOf(k)?.doubt ? "Check and post" : spot.ask ? "Post the answer" : "Post the comment");
    go.disabled = k.busy || spot.off;
    if (k.busy) go.setAttribute("aria-busy", "true");
    else go.removeAttribute("aria-busy");
  };
  /** Tells of the comments that came to the ticket while other words were in the box. */
  const tellLanded = (k: Kept): void => {
    for (const w of k.landed.splice(0)) ctx.toast(landed(w));
  };
  const typed = (value: string): void => {
    const k = keptOf(n);
    // Other words are another comment: what was said of the last is not of it.
    if (value.trim() !== k.text.trim()) k.said = "";
    k.text = value;
    draw();
  };
  words.addEventListener("input", () => typed(words.value));

  /** The ticket as it is now, or null when it cannot be read. */
  const look = async (at: number): Promise<TicketView | null> => {
    const a = await ctx.source.get("/t/" + at + "/view");
    const v = a.ok ? readView(a.body) : null;
    return v && v.issue === at ? v : null;
  };
  onSubmit(f, () => {
    const at = n;
    const v = view;
    const k = keptOf(at);
    if (!v || k.busy || spotOf(v).off) return;
    const now = k.text.trim();
    if (!now) {
      // Spaces alone pass the browser's own check.
      typed("");
      words.reportValidity();
      return;
    }
    const answers = spotOf(v).ask !== null;
    const ways: Ways = {
      look: () => look(at),
      post: async (p) => ctx.source.request("POST", "/t/" + at + "/comment", JSON.stringify({ text: p.words, answers_ask: answers, press: p.press })),
    };
    const end = press(k, v, ways, () => named(d.defaultView));
    draw();
    void end.then((done) => {
      const here = n === at && f.isConnected && view !== null;
      tellLanded(k);
      if (done) ctx.toast(DONE);
      else if (!here) ctx.toast("#" + at + ": " + k.said);
      if (n === at) draw();
      // The press went off under the keyboard: it goes back to the words.
      if (here && (d.activeElement === d.body || f.contains(d.activeElement))) words.focus();
      world.again();
    });
  });
  return {
    node: f,
    show(at, v) {
      n = at;
      view = v;
      const k = drafts.get(at);
      // The ticket came to show a comment whose end was not known.
      if (v && k) {
        const done = seen(k, v);
        tellLanded(k);
        if (done) ctx.toast(DONE);
      }
      draw();
    },
    leave() {
      f.remove();
      view = null;
    },
  };
}
