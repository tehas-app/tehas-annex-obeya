// The page's sources on the tehas kit: one feed per address of Obeya's own
// server (the spec, section 5), each with the same options wherever it is
// read, and the live stream; their paths and the requests a press makes are
// obeya-routes.js's. The feeds live as long as the page, under its owner
// (kit/state.js), so the page can ask one again after a press; the islands
// read them under <Loading> and <Errored>.
import { createEffect, createOptimisticStore, createRoot, flush, untrack } from "./kit/vendor/solid.js";
import { feed } from "./kit/feed.js";
import { stream } from "./kit/stream.js";
import { shared } from "./kit/state.js";
import { RELEASES, STATE, TICKETS, VIEW, meaning } from "./obeya-answers.js";
import { DOWN } from "./obeya-text.js";
import { PATH, bodies, signInNeeded } from "./obeya-routes.js";
import { usePage } from "./obeya-page.state.js";
import { LIVE as KIND } from "./obeya-events.js";

/** @typedef {ReturnType<typeof feed>} Feed @import { Fed, LiveEvent, Refused, ReleasesFeed, StateBody, TicketsFeed } from "./obeya-types" */

const HEADERS = { accept: "application/json" };
const ASK = { credentials: /** @type {RequestCredentials} */ ("same-origin"), headers: HEADERS };

/** @param {string} path @param {Record<number, (b: unknown) => unknown>} [accept] @returns {Feed} */
const source = (path, accept) => shared("obeya:" + path, () => {
  const f = feed(path, accept ? { ...ASK, accept: bodies(accept) } : ASK);
  createEffect(() => f.meta()?.status === 401, (out) => { if (out) signInNeeded(); });
  return f;
});

/** The person's state: their chats, pins, anchors, needs and commands. */
export const person = () => source(PATH.state(), STATE);
/** The factory's open tickets. @returns {TicketsFeed} */
export const tickets = () => source(PATH.tickets(), TICKETS);
/** The current release, the next one and the backlog. @returns {ReleasesFeed} */
export const releases = () => source(PATH.releases(), RELEASES);
/** Industry's view of ticket `n`. @param {number} n */
export const view = (n) => source(PATH.view(n), VIEW);

/**
 * The presses on their way, by key ("say", "pin:<cid>", "act:<n>:<kind>"),
 * written inside a press's action: an optimistic store, so the mark shows
 * at once and goes when the action ends, whatever its end.
 * @returns {[Record<string, boolean>, (fn: (d: Record<string, boolean>) => void) => void]}
 */
export const presses = () => shared("obeya:presses", () => createOptimisticStore(/** @type {Record<string, boolean>} */ ({})));

/**
 * The lines of the chat in view as drawn: the store's, with the person's
 * message shown before the server has it, until the action that sends it
 * ends.
 * @returns {[{ lines: import("./obeya-store.js").Line[] }, (fn: (d: { lines: import("./obeya-store.js").Line[] }) => void) => void]}
 */
export const shown = () => shared("obeya:shown", () => createOptimisticStore(() => ({ lines: usePage().state.cur.lines }), { lines: /** @type {import("./obeya-store.js").Line[]} */ ([]) }));

/** What a feed holds now, read outside the islands; null before its first answer. @template D @param {Fed<D>} f */
export function peek(f) {
  try { return untrack(() => f.data()); } catch (_) { return null; }
}

/** What is new with each answer of `f`: meta() with each that came, error() with each that did not. @param {Feed} f */
const mark = (f) => ({ m: f.meta(), e: f.error() });

/**
 * Asks `f` again and resolves once that answer has landed and is drawn,
 * whether it changed anything, failed or timed out: the kit's refresh
 * promise, which never rejects.
 * @param {Feed} f @returns {Promise<void>}
 */
export const again = async (f) => { await f.refresh(); };

/** A 4xx ends the live stream for good; the kit would ask again. Defined once: it is part of the stream's key. @param {number} status */
const refused = (status) => status >= 400 && status < 500;
// After the server ends the stream it is asked for again at once, as the
// page's own client did; after a failure the kit backs off from 1 s to 30 s.
const LIVE = { format: /** @type {"sse"} */ ("sse"), credentials: ASK.credentials, headers: { accept: "text/event-stream" }, end: refused, ended: 0 };

/** The stream's opening event carries the server's time: the page's clock is set by it. @param {{ data: { kind?: string, at?: unknown } }} event */
const opened = ({ data: e }) => { if (e.kind === KIND.opened && typeof e.at === "number") usePage().actions.clock(e.at - Date.now()); };

/** The factory's events the stream brought, raised or refused. A refused one is dropped, never guessed or rewritten, and only counted. */
export const envelopes = { raised: 0, refused: 0 };
/** The kit's events.js, loaded with the first factory event, not in the first view. @type {Promise<typeof import("./kit/events.js")> | null} */
let kit = null;

/**
 * Raises a factory event through the kit, in the order they came. Obeya's
 * own events carry their `kind`; an envelope cannot, as `raise` refuses a
 * field that is not an envelope's.
 * @param {{ type: string, data: unknown }} e
 */
function factory({ type, data }) {
  if (!data || typeof data !== "object" || "kind" in data) return;
  const envelope = /** @type {import("./kit/events.js").Envelope} */ (data);
  kit = kit || import("./kit/events.js");
  kit.then(({ raise }) => {
    try {
      if (type !== envelope.event) throw new TypeError("raise: named other than its envelope");
      raise(envelope);
      envelopes.raised++;
    } catch {
      envelopes.refused++;
    }
  }, () => {
    // Not loaded: this one is dropped, and the next asks again.
    kit = null;
    envelopes.refused++;
  });
}

/**
 * The live stream, server-sent events, heard by each of `on` while the
 * root that asked lives, and the factory's events among them raised
 * through the kit. A 4xx ends it, and `out` gets what it means
 * ("sign-in" for a 401) and the server's sentence, read from the refused
 * answer's body.
 * @param {((e: LiveEvent) => void)[]} on @param {(why: import("./obeya-answers.js").Why, text: string) => void} out
 * @returns {() => void} closes it
 */
export function live(on, out) {
  return createRoot((dispose) => {
    // One connection: the listeners differ, the options do not. The clock
    // is set first, as the stream opens.
    const [s] = [opened, ...on, factory].map((fn) => stream(PATH.live(), { ...LIVE, on: fn }));
    createEffect(() => (s.state() === "closed" && refused(s.status()) ? s.status() : 0), (status) => {
      if (!status) return;
      const body = /** @type {Refused} */ (untrack(() => s.error()))?.data;
      dispose();
      out(meaning("live", status), body && typeof body.error === "string" ? body.error : "");
    });
    return dispose;
  });
}

/**
 * Runs `fn` with each value `read` gives, in a root of the page's that
 * `stop` disposes: the page follows its store this way, outside the
 * islands.
 * @template T @param {() => T} read @param {(v: T, prev?: T) => void} fn
 */
export const follow = (read, fn) => createRoot((dispose) => { createEffect(read, fn); return dispose; });

/**
 * The person's state into `took` each time /state answers 200, the same
 * as before or not, so a sign-in that asks again is always heard. An
 * answer that failed goes into `failed` with its sentence; a 401 into
 * neither, since it asks for a sign-in.
 * @param {(b: StateBody) => void} took @param {(why: string) => void} failed
 */
export const each = (took, failed) => createRoot((dispose) => {
  const f = person();
  createEffect(() => ({ b: f.data(), ...mark(f) }), {
    effect: ({ b, e }) => { if (e) failed(DOWN); else if (b.signIn) return; else if (b.down) failed(b.error); else took(b); },
    error: () => { failed(DOWN); },
  });
  return dispose;
});

/**
 * Lands the page store's writes now, so the controller reads what it
 * wrote; inside a press's action they are still held until it ends.
 */
export const land = () => flush();

/** Resolves with what `read` gives once it is truthy. @template T @param {() => T} read @returns {Promise<T>} */
export const when = (read) => new Promise((done) => {
  createRoot((dispose) => {
    createEffect(read, (v) => {
      if (!v) return;
      dispose();
      done(v);
    });
  });
});
