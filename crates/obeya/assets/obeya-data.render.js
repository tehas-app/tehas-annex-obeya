// The page's sources on the tehas kit: one feed per address of Obeya's own
// server (the spec, section 5), each with the same options wherever it is
// read, the live stream, and the requests a press makes. The feeds live as
// long as the page, under its owner (kit/state.js), so the page can ask one
// again after a press; the islands read them under <Loading> and <Errored>.
import { createEffect, createOptimisticStore, createRoot, flush, untrack } from "./kit/vendor/solid.js";
import { feed } from "./kit/feed.js";
import { stream } from "./kit/stream.js";
import { press } from "./kit/press.js";
import { shared } from "./kit/state.js";
import { RELEASES, STATE, TICKETS, VIEW, why } from "./obeya-answers.js";
import { DOWN } from "./obeya-text.js";
import { usePage } from "./obeya-page.state.js";

/** @typedef {ReturnType<typeof feed>} Feed */
/** @typedef {{ status: number, body: any }} Answer */

/** Where the page's calls go: `/api/f/<factory><path>`. @param {string} path */
export const api = (path) => "/api/f/" + (globalThis.document?.body?.dataset.obeyaFactory || "") + path;

const HEADERS = { accept: "application/json" };
const ASK = { credentials: /** @type {RequestCredentials} */ ("same-origin"), headers: HEADERS };

/** @type {() => void} */
let signIn = () => {};
/** What a 401 does: the page asks for a sign-in. @param {() => void} fn */
export const onSignIn = (fn) => { signIn = fn; };

/** @param {string} path @param {Record<number, any>} [accept] @returns {Feed} */
const source = (path, accept) => shared("obeya:" + path, () => {
  const f = feed(api(path), accept ? { ...ASK, accept } : ASK);
  createEffect(() => f.meta()?.status === 401, (out) => { if (out) signIn(); });
  return f;
});

/** The person's state: their chats, pins, anchors, needs and commands. */
export const person = () => source("/state", STATE);
/** The factory's open tickets. */
export const tickets = () => source("/tickets", TICKETS);
/** The current release, the next one and the backlog. */
export const releases = () => source("/releases", RELEASES);
/** Industry's view of ticket `n`. @param {number} n */
export const view = (n) => source("/t/" + n + "/view", VIEW);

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

/** What a feed holds now, read outside the islands; null before its first answer. @param {Feed} f */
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

/**
 * One request to Obeya's server, as a kit press: its status and its JSON,
 * never thrown. A request that could not be made is status 0, with DOWN.
 * @param {string} method @param {string} path @param {any} [body]
 * @returns {Promise<Answer>}
 */
export async function call(method, path, body) {
  let a;
  try {
    // As text: a 2xx whose body is not JSON keeps its status, with {}.
    const r = await press(path, { ...ASK, method, body, parse: "text" });
    let b = null;
    try { b = JSON.parse(r.data); } catch (_) { /* not JSON */ }
    a = { status: r.status, body: b && typeof b === "object" ? b : {} };
  } catch (e) {
    const err = /** @type {any} */ (e);
    a = typeof err.status === "number" ? { status: err.status, body: err.data && typeof err.data === "object" ? err.data : {} } : { status: 0, body: { error: DOWN } };
  }
  if (a.status === 401) signIn();
  return a;
}

/** The sentence of an answer. @param {Answer} a */
export const said = (a) => why(a.body);

/** A 4xx ends the live stream for good; the kit would ask again. Defined once: it is part of the stream's key. @param {number} status */
const refused = (status) => status >= 400 && status < 500;
// After the server ends the stream it is asked for again at once, as the
// page's own client did; after a failure the kit backs off from 1 s to 30 s.
const LIVE = { format: /** @type {"ndjson"} */ ("ndjson"), credentials: ASK.credentials, headers: { accept: "application/x-ndjson" }, end: refused, ended: 0 };

/**
 * The live stream, JSON lines, heard by each of `on` while the root that
 * asked lives. A 4xx ends it, and `out` gets the status and the server's
 * sentence, read from the refused answer's body.
 * @param {((e: { data: any }) => void)[]} on @param {(status: number, text: string) => void} out
 * @returns {() => void} closes it
 */
export function live(on, out) {
  return createRoot((dispose) => {
    // One connection: the listeners differ, the options do not.
    const [s] = on.map((fn) => stream(api("/live"), { ...LIVE, on: fn }));
    createEffect(() => (s.state() === "closed" && refused(s.status()) ? s.status() : 0), (status) => {
      if (!status) return;
      const body = /** @type {any} */ (untrack(() => s.error()))?.data;
      dispose();
      out(status, body && typeof body.error === "string" ? body.error : "");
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
 * @param {(b: any) => void} took @param {(why: string) => void} failed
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
