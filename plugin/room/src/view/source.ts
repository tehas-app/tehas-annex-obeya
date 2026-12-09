// The view's way to its annex: the one place that speaks to the outside
// world, and it speaks only on the port the host handed this load. The
// frame has no network of its own (the sandbox allows scripts alone), so a
// read or a press travels as a `request` message and the host's relay
// answers it as the annex would (the U1 channel, tehas-app/tehas-factory#4485
// and tehas-app/tehas-industry#2528; the wire is this file and the host's
// reply, pinned by tests/f2.test.mjs). A host that cannot relay answers
// with the refusal the vendored host element names for an unknown message
// (host/fun/kit/plugin-view.js, api/plugin-view-error.schema.json). Nothing
// here builds a URL or calls fetch: paths are the annex's own, and who
// answers them is the host's knowledge, not ours (std4 R2, hard rule 2).
// `subscribe` and the live stream are not this file's yet: they come with
// the relay's second half (P6).

import type { Answer, HostPort, RelayReply, RelayRequest, Source } from "./types.js";

/** The channel's version, `v` of every message. */
export const VERSION = 1;

/** How long an ask waits for its host before it is called lost (R6). */
const SILENCE_MS = 15000;

/** An answer's text as JSON, or null when it is none. @param {string} t */
const parse = (t: string): unknown => {
  try {
    return JSON.parse(t);
  } catch {
    return null;
  }
};

/**
 * The source on one load's port: `request` sends one ask and waits for its
 * answer, paired by `at`; a reply that names no ask of ours is passed by.
 * Two named outcomes fail an ask closed, both as status 0 with no body:
 * the host's refusal of a message it cannot relay, and silence past the
 * time limit, like a network that never answered. The serving side's own
 * outcome, a program out of reach, is the proxy's 502 (built/serve.mjs).
 * @param {HostPort} port
 * @returns {Source}
 */
export function createSource(port: HostPort): Source {
  const waiting = new Map<string, (a: Answer) => void>();
  const loseAll = (): void => {
    for (const [, settled] of waiting) settled({ ok: false, status: 0, body: null });
    waiting.clear();
  };
  port.onmessage = (event: { data: unknown }): void => {
    const m = event.data as RelayReply | { type?: unknown; v?: unknown } | null;
    if (m === null || typeof m !== "object" || m.v !== VERSION) return;
    if (m.type === "error") {
      // The host refused this message: every ask of ours on this load is
      // as good as unanswered, and a page must not wait on it forever.
      loseAll();
      return;
    }
    if (m.type !== "reply") return;
    const reply = m as RelayReply;
    const settled = waiting.get(reply.at);
    if (settled === undefined) return;
    waiting.delete(reply.at);
    settled({ ok: reply.status >= 200 && reply.status < 300, status: reply.status, body: parse(reply.text) });
  };
  let asks = 0;
  const request = (method: string, path: string, body?: string): Promise<Answer> => {
    const at = "r" + ++asks;
    const message: RelayRequest = { type: "request", v: VERSION, at, method, path };
    if (body !== undefined) message.body = body;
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
    }, SILENCE_MS);
    port.postMessage(message);
    return answered;
  };
  return {
    request,
    get: (path: string): Promise<Answer> => request("GET", path),
  };
}
