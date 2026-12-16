// The view's way to its annex: the one place that speaks to the outside
// world, and it speaks only on the port the host handed this load. The
// frame has no network of its own (the sandbox allows scripts alone), so a
// read or a press travels as a `request {id, method, path, body?}` and the
// host's relay answers it with the annex's `response {id, status, body}`,
// or with `end {id, why}` when it has none to give (tehas-factory's
// api/plugin-view-*.schema.json, the host element's channel). Nothing here
// builds a URL or calls fetch: a path is relative to the annex's API root,
// under the factory's scope, and who answers it is the host's knowledge,
// not ours (std4 R2, hard rule 2).
// The scope is the host's too: on the view's ready the host answers with
// its context, and the factory the room shows is that context's `part`
// (readContext), never a part of the frame's own address.
// The live stream is the relay's second half: `subscribe {id, path}` on
// the same port, answered with one `event {id, name, data}` per event of
// the annex's stream and one `end {id, why}` when it stops. The why is
// handed to the caller as the host says it: refused (a refused read), lost
// (the annex's stream dropped), closed (the host closed it), down (the
// annex is out of reach), reload (the annex does not serve the version
// this view was loaded as), or a word a later release adds, which is still
// an end. A call or a stream ended `reload` also tells the room, through
// onReload, that a newer version is ready.

import type { Answer, HostContext, HostPort, RelayRequest, RelayResponse, Source } from "./types.js";

/** Why a stream ended, as the host says it; a word not named here is still an end. */
export type EndWhy = "refused" | "lost" | "closed" | "down" | "reload" | (string & {});

/** One event of a stream: its name and its data, as the annex sent them. */
export interface StreamEvent {
  name: string;
  data: string;
}

/** What the view sends to open a stream. */
export interface RelaySubscribe {
  type: "subscribe";
  v: 1;
  id: string;
  path: string;
}

/** The source with the stream beside the asks. */
export interface LiveSource extends Source {
  /**
   * Opens the stream at `path` (relative to the factory scope): each event
   * goes to `onEvent`, and its end, once, to `onEnd` with the host's why.
   * The returned call stops hearing it: neither is called after it. The
   * wire has no message to close a stream, so the host's stream runs on
   * until it ends or the load does. A path that could leave the scope is
   * never sent, and its stream ends refused.
   */
  subscribe(path: string, onEvent: (e: StreamEvent) => void, onEnd?: (why: EndWhy) => void): () => void;
  /**
   * Hears each end the host gives with why `reload`, of a call or of a
   * stream: the annex does not serve the version this view was loaded as.
   */
  onReload(fn: () => void): void;
}

/** The channel's version, `v` of every message. */
export const VERSION = 1;

/**
 * How long an ask waits for its host before it is called lost (R6). The
 * host's relay always settles each call it takes, with the annex's
 * response or an end, and the slowest of its links gives a call 35
 * seconds (the page's relay, over industry's 30 for the annex). An ask
 * given up sooner would still count as in flight at the host until the
 * relay settles it, and a slow write could land after the room called it
 * failed. So this limit is past the relay's own, and only a host outside
 * the contract ever reaches it.
 */
export const ASK_MS = 40000;
/** How long the room waits for its host's context, which needs no relay. */
const CONTEXT_MS = 15000;

/**
 * Whether a stream's path stays relative to the factory scope: it starts
 * with a letter or a digit, holds no space, control, colon, star,
 * backslash or hash, and its path part (before any query) holds no empty
 * segment, no dot segment, and no encoded dot, slash or backslash. The
 * relay's own check (streamPathFits) keeps the scope and refuses an empty
 * segment, a dot segment and any encoded dot in the path part as well;
 * this second wall also refuses an encoded slash or backslash, which a
 * server that decodes them first could read as a step out.
 * @param {string} path
 */
const pathFits = (path: string): boolean => {
  if (typeof path !== "string" || path.length > 2048) return false;
  if (!/^[A-Za-z0-9][^\u0000-\u001F\u007F-\u009F\s:*\\#]*$/.test(path)) return false;
  const q = path.indexOf("?");
  const only = q < 0 ? path : path.slice(0, q);
  if (only.includes("//") || /%(2e|2f|5c)/i.test(only)) return false;
  return !/(^|[/?])(\.|%2e){1,2}([/?]|$)/i.test(path);
};

/** A press's body as the JSON value it holds, or the text when it holds none. @param {string} t */
const parse = (t: string): unknown => {
  try {
    return JSON.parse(t);
  } catch {
    return t;
  }
};

/** A word of the context, when it fits its grammar; null when it does not. */
const word = (v: unknown, grammar: RegExp): string | null => (typeof v === "string" && grammar.test(v) ? v : null);

/** The context of a host that names no factory: nothing at all. */
const NO_CONTEXT: HostContext = { part: null, view: null, theme: null, locale: null, framed: null };

/**
 * The host's context, once it comes on `port`: the first message of type
 * `context` on this channel's version, each word read by its grammar
 * (api/plugin-view-context.schema.json), one outside it read as none. A
 * part the host names outside its grammar is no factory: the room shows
 * none rather than guess. What comes before it is passed by. A host that
 * says no context within `ms` (fifteen seconds), or answers with its
 * error first, names no factory either: the room never waits for good
 * (R6). The port is left to the source the caller makes next.
 * @param {HostPort} port @param {number} [ms]
 * @returns {Promise<HostContext>}
 */
export function readContext(port: HostPort, ms: number = CONTEXT_MS): Promise<HostContext> {
  return new Promise((done) => {
    const told = (c: HostContext): void => {
      clearTimeout(timer);
      port.onmessage = null;
      done(c);
    };
    const timer = setTimeout(() => told(NO_CONTEXT), ms);
    port.onmessage = (event: { data: unknown }): void => {
      const m = event.data as Record<string, unknown> | null;
      if (m === null || typeof m !== "object" || m.v !== VERSION) return;
      if (m.type === "error") return told(NO_CONTEXT);
      if (m.type !== "context") return;
      told({
        part: word(m.part, /^[a-z0-9][a-z0-9-]{0,62}$/),
        view: word(m.view, /^[a-z-]{1,16}$/),
        theme: word(m.theme, /^[a-z][a-z0-9-]{0,31}$/),
        locale: word(m.locale, /^[A-Za-z]{2,8}(-[A-Za-z0-9]{1,8}){0,8}$/),
        framed: word(m.framed, /^[0-9A-Za-z][0-9A-Za-z.+-]{0,63}$/),
      });
    };
  });
}

/**
 * The source on one load's port, for the factory `part` the host named:
 * every path is asked under `f/<part>/` of the annex's API root.
 * `request` sends one ask and waits for its answer, paired by `id`; a
 * response that names no ask of ours is passed by, and an end of an ask
 * settles it closed, status 0 with no body, as one never answered.
 * Two named outcomes fail an ask closed, both as status 0 with no body:
 * the host's refusal of a message it cannot relay, and silence past the
 * time limit, like a network that never answered. The serving side's own
 * outcome, a program out of reach, is the proxy's 502 (built/serve.mjs).
 * `subscribe` opens a stream, paired by `id`: its events and its one end
 * reach the caller, and an event or an end that names no stream of ours
 * is passed by. A stream has no silence limit: it may say nothing for
 * long, and the host's end is its outcome.
 * @param {HostPort} port
 * @returns {LiveSource}
 */
export function createSource(port: HostPort, part: string): LiveSource {
  const scope = "f/" + part + "/";
  const reloads: (() => void)[] = [];
  const reload = (): void => {
    for (const fn of reloads) fn();
  };
  const waiting = new Map<string, (a: Answer) => void>();
  const streams = new Map<string, { heard: boolean; onEvent: (e: StreamEvent) => void; onEnd: (why: EndWhy) => void }>();
  const loseAll = (): void => {
    for (const [, settled] of waiting) settled({ ok: false, status: 0, body: null });
    waiting.clear();
  };
  /** Ends stream `id` with `why`, once. @param {string} id @param {EndWhy} why */
  const endStream = (id: string, why: EndWhy): void => {
    const s = streams.get(id);
    if (s === undefined) return;
    streams.delete(id);
    s.onEnd(why);
  };
  // Which message a host error answers. The error names none, but the
  // relay contract fixes enough to tell: the host refuses a message as it
  // hears it, so the errors come in the order the view sent the messages
  // they answer, each answers one message sent before it came, and a
  // message the host shows it took (a reply to an ask, an event or an end
  // of a stream) is no error's. Replies, events and ends come whenever the
  // relay has them: before the errors, between them or after. So the held
  // errors are matched to the messages in order: error k answers a message
  // still in doubt, sent before error k came, later than error k minus
  // one's. Each error's lowest message is found from the first error
  // forward and its highest from the last error back; every message in
  // doubt between the two can be its, and no other can. When one alone is
  // left, the error is its, and if that is a subscribe that has heard
  // nothing, its stream ends. The bounds are worked out again after each
  // error and each taken message, so the rule holds in any order the
  // contract allows. Until an error is settled each stream is kept: a busy
  // press or an ask over the rate never ends a stream the host took, and
  // its later events still come; its own end or an event decides it.
  type Sent = { kind: "request" | "subscribe"; key: string };
  /** Messages sent and not shown taken, by number. */
  const unproven = new Map<number, Sent>();
  const seqOf = new Map<string, number>();
  /** Errors held in arrival order: the messages sent when each came, and the one it answers once known. */
  const held: { upTo: number; code: unknown; seq?: number }[] = [];
  let sent = 0;
  /** Every error before the held ones is settled, the last of them at this message. */
  let base = 0;
  const track = (kind: Sent["kind"], key: string): void => {
    sent += 1;
    unproven.set(sent, { kind, key });
    seqOf.set(kind + ":" + key, sent);
  };
  /** Forgets message `seq`: taken, settled or no error's. */
  const forget = (seq: number): Sent | undefined => {
    const was = unproven.get(seq);
    if (was === undefined) return undefined;
    unproven.delete(seq);
    seqOf.delete(was.kind + ":" + was.key);
    return was;
  };
  /** Ends what the error `code` answered, when it is a stream that heard nothing. */
  const blame = (seq: number, code: unknown): void => {
    const was = forget(seq);
    if (was === undefined || was.kind !== "subscribe") return;
    const s = streams.get(was.key);
    if (s === undefined || s.heard) return;
    // Too busy for it now is out of reach for now; any other code refuses
    // it for good, a code this release does not know among them
    // (api/plugin-view-error.schema.json: a view reads a code it does not
    // know as a refusal).
    endStream(was.key, code === "too-many" || code === "busy" ? "down" : "refused");
  };
  /** Settles every held error the messages now pin down, by the rule above. */
  const settle = (): void => {
    for (;;) {
      // The messages in doubt, in the order sent (a map keeps the order
      // they were put in, and they are put in numbered).
      const open = [...unproven.keys()];
      // Lowest first: past the one before, sent before it came. An error
      // with none it can answer is not one this rule can place (a host
      // outside the contract); it is let go, and the rest worked out again.
      const low: number[] = [];
      let prev = base;
      let i = 0;
      let lost = -1;
      for (let k = 0; k < held.length && lost < 0; k++) {
        const e = held[k]!;
        while (i < open.length && open[i]! <= prev) i++;
        const at = e.seq ?? (i < open.length && open[i]! <= e.upTo ? open[i] : undefined);
        if (at === undefined || at <= prev) lost = k;
        else low.push((prev = at));
      }
      if (lost >= 0) {
        held.splice(lost, 1);
        continue;
      }
      // Highest last: before the one after, sent before it came.
      const high: number[] = new Array<number>(held.length);
      let next = Infinity;
      let j = open.length - 1;
      for (let k = held.length - 1; k >= 0; k--) {
        const e = held[k]!;
        const top = Math.min(next - 1, e.upTo);
        while (j >= 0 && open[j]! > top) j--;
        high[k] = next = e.seq ?? (j >= 0 && open[j]! >= low[k]! ? open[j]! : low[k]!);
      }
      for (let k = 0; k < held.length; k++) {
        const e = held[k]!;
        if (e.seq !== undefined || low[k] !== high[k]) continue;
        e.seq = low[k]!;
        blame(e.seq, e.code);
      }
      // A message below the last error's lowest that no held error can
      // answer is no error's, now or later: a later error answers a
      // message past every held one's. The bounds rise with k, so one walk
      // covers them.
      const floor = held.length > 0 ? low[low.length - 1]! : base;
      let k = 0;
      for (const seq of open) {
        if (seq >= floor) break;
        while (k < held.length && (held[k]!.seq !== undefined || high[k]! < seq)) k++;
        if (k < held.length && low[k]! <= seq) continue;
        forget(seq);
      }
      // Settled errors at the front are done with.
      while (held[0]?.seq !== undefined) base = held.shift()!.seq!;
      return;
    }
  };
  /** The host took the message `kind` `key`: it is no error's. */
  const taken = (kind: Sent["kind"], key: string): void => {
    const seq = seqOf.get(kind + ":" + key);
    if (seq === undefined) return;
    forget(seq);
    if (held.length > 0) settle();
  };
  /** A host error: whose it may be, by the rule above. */
  const refused = (code: unknown): void => {
    held.push({ upTo: sent, code });
    settle();
  };
  port.onmessage = (event: { data: unknown }): void => {
    const m = event.data as RelayResponse | { type?: unknown; v?: unknown; id?: unknown; code?: unknown } | null;
    if (m === null || typeof m !== "object" || m.v !== VERSION) return;
    if (m.type === "error") {
      // The host refused a message: every ask of ours on this load is as
      // good as unanswered, and a page must not wait on it forever. A
      // stream ends only when the error is its (the rule above).
      loseAll();
      refused((m as { code?: unknown }).code);
      return;
    }
    if (m.type === "event") {
      const e = m as { id?: unknown; name?: unknown; data?: unknown };
      if (typeof e.id === "string") taken("subscribe", e.id);
      const s = typeof e.id === "string" ? streams.get(e.id) : undefined;
      if (s === undefined || typeof e.name !== "string" || typeof e.data !== "string") return;
      s.heard = true;
      s.onEvent({ name: e.name, data: e.data });
      return;
    }
    if (m.type === "end") {
      const e = m as { id?: unknown; why?: unknown };
      if (typeof e.id !== "string") return;
      const why = typeof e.why === "string" && e.why !== "" ? e.why : "lost";
      // The room hears of a newer version before the caller of the call
      // ended does, so what that caller would say can be held back.
      if (why === "reload") reload();
      const ask = waiting.get(e.id);
      if (ask !== undefined) {
        // A call the host had no response for: as good as unanswered.
        taken("request", e.id);
        waiting.delete(e.id);
        ask({ ok: false, status: 0, body: null });
      } else {
        taken("subscribe", e.id);
        if (!streams.has(e.id)) return;
        endStream(e.id, why);
      }
      return;
    }
    if (m.type !== "response") return;
    const answer = m as RelayResponse;
    if (typeof answer.id === "string") taken("request", answer.id);
    const settled = waiting.get(answer.id);
    if (settled === undefined || typeof answer.status !== "number") return;
    waiting.delete(answer.id);
    settled({ ok: answer.status >= 200 && answer.status < 300, status: answer.status, body: answer.body ?? null });
  };
  let asks = 0;
  const request = (method: string, path: string, body?: string): Promise<Answer> => {
    // A path of the factory's own ("/state"): one that could leave the
    // scope is never sent, and settles closed.
    // A raw "*", which a query may carry (encodeURIComponent leaves it),
    // is outside the path's grammar; encoded it means the same.
    const asked = path.slice(1).replace(/\*/g, "%2A");
    if (!path.startsWith("/") || !pathFits(asked)) return Promise.resolve({ ok: false, status: 0, body: null });
    const at = "r" + ++asks;
    const message: RelayRequest = { type: "request", v: VERSION, id: at, method, path: scope + asked };
    if (body !== undefined) message.body = parse(body);
    const answered = new Promise<Answer>((done) => {
      waiting.set(at, (a: Answer) => {
        clearTimeout(timer);
        done(a);
      });
    });
    const timer = setTimeout(() => {
      const settled = waiting.get(at);
      if (settled === undefined) return;
      waiting.delete(at);
      settled({ ok: false, status: 0, body: null });
    }, ASK_MS);
    track("request", at);
    port.postMessage(message);
    return answered;
  };
  let opened = 0;
  const subscribe = (path: string, onEvent: (e: StreamEvent) => void, onEnd?: (why: EndWhy) => void): (() => void) => {
    const id = "s" + ++opened;
    streams.set(id, { heard: false, onEvent, onEnd: onEnd ?? ((): void => {}) });
    if (!pathFits(path)) {
      // Never sent: it ends refused, after the caller holds its stop.
      queueMicrotask(() => endStream(id, "refused"));
      return (): void => {
        streams.delete(id);
      };
    }
    const message: RelaySubscribe = { type: "subscribe", v: VERSION, id, path: scope + path };
    track("subscribe", id);
    port.postMessage(message);
    return (): void => {
      streams.delete(id);
    };
  };
  return {
    request,
    get: (path: string): Promise<Answer> => request("GET", path),
    subscribe,
    onReload: (fn: () => void): void => {
      reloads.push(fn);
    },
  };
}
