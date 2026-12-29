// The place to write a comment on a ticket with no chat (D54): a form of the
// ticket view's, under the comments and over the foot. The words are posted
// as the person's. Where the ticket waits for a person the same place is
// offered as the answer, and it says what a comment does there and what it
// does not.
//
// A comment is not posted twice when its answer is lost. Each press has a
// name, kept with the words until they are posted: sent again it is the same
// press, and industry, which keeps a press by that name for half an hour once
// its end is not known, and for good once it posted, posts it once. Beside
// that, a press sent again reads the ticket first and sends nothing when the
// words are there, or when the ticket cannot be read. So an answer that did
// not come is said as not known, never as not posted. The words are kept for
// each ticket as long as the page is open, and no longer.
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
export const DONE = "The comment is on the ticket.";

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

/** Whether a logbook entry holds `words`: whole, or as far as the annex gave it. @param {LogEntry} e @param {string} words */
export function holds(e: LogEntry, words: string): boolean {
  const mine = plain(words);
  if (!e.more) return plain(e.text) === mine;
  const start = plain(e.text.replace(/…$/, ""));
  return start !== "" && mine.length > start.length && mine.startsWith(start);
}

/** How many comments of the person's own on the ticket hold `words`. @param {TicketView} v @param {string} words */
export const mineOn = (v: TicketView, words: string): number =>
  v.log.filter((e) => e.kind !== "opened" && e.kind !== "closed" && v.you !== "" && e.who.toLowerCase() === v.you.toLowerCase() && holds(e, words)).length;

/** A press of a comment: its name, its words, and how many of the person's comments said the same when it was first made. */
export interface Sending {
  press: string;
  words: string;
  had: number;
}

/**
 * The press that `words` go by: the one made before when they are the same
 * words, else a new one, named by `fresh`.
 * @param {Sending | null} was @param {TicketView} v @param {string} words @param {() => string} fresh
 */
export function sendingOf(was: Sending | null, v: TicketView, words: string, fresh: () => string): Sending {
  return was && was.words === words ? was : { press: fresh(), words, had: mineOn(v, words) };
}

/** Whether the ticket shows what `s` posted. @param {Sending} s @param {TicketView} v */
export const isThere = (s: Sending, v: TicketView): boolean => mineOn(v, s.words) > s.had;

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

/** What is kept for a ticket while its words are not posted. */
interface Kept {
  text: string;
  said: string;
  sending: Sending | null;
  /** Whether a press was made whose end is not known. */
  doubt: boolean;
  busy: boolean;
}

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
    const made: Kept = { text: "", said: "", sending: null, doubt: false, busy: false };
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
    text(go, k.busy ? "Posting…" : k.doubt ? "Check and post" : spot.ask ? "Post the answer" : "Post the comment");
    go.disabled = k.busy || spot.off;
    if (k.busy) go.setAttribute("aria-busy", "true");
    else go.removeAttribute("aria-busy");
  };
  const typed = (value: string): void => {
    const k = keptOf(n);
    k.text = value;
    // Other words are another comment: what was said of the last is not of it.
    if (k.sending && value.trim() !== k.sending.words) {
      k.doubt = false;
      k.said = "";
    }
    draw();
  };
  words.addEventListener("input", () => typed(words.value));

  /** The ticket as it is now, or null when it cannot be read. */
  const look = async (at: number): Promise<TicketView | null> => {
    const a = await ctx.source.get("/t/" + at + "/view");
    const v = a.ok ? readView(a.body) : null;
    return v && v.issue === at ? v : null;
  };
  /** Sends `k`'s words to ticket `at`, unless the ticket shows them already; says what to tell, "" once they are posted. */
  const send = async (at: number, k: Kept, s: Sending, again: boolean, answers: boolean): Promise<string> => {
    if (again) {
      const v = await look(at);
      if (!v) return UNREAD;
      if (isThere(s, v)) return "";
    }
    const came = cameOf(await ctx.source.request("POST", "/t/" + at + "/comment", JSON.stringify({ text: s.words, answers_ask: answers, press: s.press })));
    if (came.how === "posted") return "";
    if (came.how === "refused") return came.why;
    // A question the view did not show yet: the ticket is read again, and the
    // place then says that the words are its answer.
    if (came.how === "asks") return "The millwright waits for an answer here, so your words would be taken as it. Nothing was posted. Press again to post them as the answer.";
    k.doubt = true;
    const v = await look(at);
    return v && isThere(s, v) ? "" : UNKNOWN;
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
    const again = k.sending !== null && k.sending.words === now;
    const s = (k.sending = sendingOf(k.sending, v, now, () => named(d.defaultView)));
    k.busy = true;
    k.said = "";
    draw();
    void send(at, k, s, again, spotOf(v).ask !== null)
      .catch(() => {
        k.doubt = true;
        return UNKNOWN;
      })
      .then((why) => {
        k.busy = false;
        k.said = why;
        const here = n === at && f.isConnected && view !== null;
        if (!why) {
          drafts.delete(at);
          ctx.toast(DONE);
        } else if (!here) ctx.toast("#" + at + ": " + why);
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
      if (v && k && k.doubt && !k.busy && k.sending && isThere(k.sending, v)) {
        drafts.delete(at);
        ctx.toast(DONE);
      }
      draw();
    },
    leave() {
      f.remove();
      view = null;
    },
  };
}
