// The F2 relay (the U1 channel, tehas-app/tehas-factory#4485 and
// tehas-app/tehas-industry#2528): the one module that turns a view's
// `request` into a call on the annex and back into a `reply`. The oracle's
// fake host (built/page.mjs) and the plugin's relay tests (tests/f2.test.mjs)
// both ride this module, so the two cannot diverge on the wire. The wire
// itself is src/view/source.ts and its reply, pinned by those tests.
//
// Pure by plain rule: no DOM, no clock, no server of its own. The caller
// hands the fetch, and under the kit's built driver that fetch is the
// driver's own, so the quiet waits count every relayed call. The other
// named outcome sits on the serving side (built/serve.mjs): a program out
// of reach answers 502 there; status 0 here means a call never made.
//
// The second half is the stream (tehas-app/tehas-factory#4517): a view's
// `subscribe {id, path}` opens the annex's server-sent events, each comes
// back as `event {id, name, data}` and the stream's close as one
// `end {id, why}`. A subscribe's path is relative to the factory scope the
// view was opened for (the relay root, API_PREFIX here) and never leaves
// it. A refused read (a 4xx, or a path or id the contract refuses) ends
// with why "refused", an annex out of reach (no answer, or a 5xx) with
// "down", a stream the annex closed with "lost", and one the host closed
// with "closed".

/** Where the sample factory's annex answers, under the fixture's address. */
export const API_PREFIX = "/api/f/acme-web";

/** The most streams one load holds open at once (the relay contract). */
export const OPEN_STREAMS = 4;

/** The methods a view may ask the host to make for it. */
const METHODS = ["GET", "POST", "PUT", "PATCH", "DELETE"];

/**
 * Whether an ask path stays inside the annex: an absolute path of the
 * annex's own, with no way out. The guard reads the address the way the
 * driver's fetch will resolve it (the WHATWG parser, new URL under
 * kit/driver-built.js), so a dot segment cannot hide behind a backslash
 * the parser folds to a slash or a tab or newline it drops: those
 * characters may not ride in an ask at all, and the pathname the parser
 * settles on must stay under the prefix. A second slash, a full URL and
 * an encoded dot are refused as before. The query rides along untouched:
 * it is part of the address, not a path, and the annex reads it.
 * @param {string} path
 */
function staysInside(path) {
  if (!path.startsWith("/") || path.startsWith("//")) return false;
  if (/[\\\t\r\n]/.test(path)) return false;
  const q = path.indexOf("?");
  const only = q < 0 ? path : path.slice(0, q);
  if (only.includes("//") || only.includes("://") || /%2e/i.test(only)) return false;
  if (/(^|\/)\.{1,2}(\/|$)/.test(only)) return false;
  const at = new URL(API_PREFIX + path, "http://x");
  return at.pathname.startsWith(API_PREFIX + "/");
}

/**
 * Makes one ask's call and answers with what came back. A call that never
 * reached the annex answers as status 0, like a network that stayed
 * silent; a method off the list and a path that would leave the annex
 * prefix are never made at all.
 * @param {typeof fetch} fetchHere @param {string} base @param {{ method?: string, path?: string, body?: string }} ask
 * @returns {Promise<{ status: number, text: string }>}
 */
export async function relayCall(fetchHere, base, ask) {
  const method = String(ask.method || "GET").toUpperCase();
  if (!METHODS.includes(method) || typeof ask.path !== "string" || !staysInside(ask.path)) {
    return { status: 0, text: "" };
  }
  /** @type {RequestInit} */
  const init = { method };
  if (ask.body !== undefined && ask.body !== null) {
    init.body = String(ask.body);
    init.headers = { "content-type": "application/json" };
  }
  try {
    const r = await fetchHere(base + ask.path, init);
    return { status: r.status, text: await r.text() };
  } catch {
    return { status: 0, text: "" };
  }
}

/**
 * The answer's message: the same `at` the ask carried, so the view pairs
 * it with its own waiting call.
 * @param {{ at?: string }} ask @param {{ status: number, text: string }} made
 * @returns {{ type: "reply", v: 1, at: string | undefined, status: number, text: string }}
 */
export function replyMessage(ask, made) {
  return { type: "reply", v: 1, at: ask.at, status: made.status, text: made.text };
}

/** A stream's id and an event's name, as the contract has them. */
const STREAM_ID = /^[A-Za-z0-9_-]{1,32}$/;
const EVENT_NAME = /^[A-Za-z0-9._-]{1,64}$/;

/**
 * Whether a subscribe's path fits the contract and stays under the relay
 * root: relative (it starts with a letter or digit), no control
 * character, space, colon, star, backslash or hash, no dot segment, at
 * most 2048 long; then the same guard as an ask's, read from the root.
 * @param {unknown} path
 */
function streamPathFits(path) {
  if (typeof path !== "string" || path.length < 1 || path.length > 2048) return false;
  if (!/^[A-Za-z0-9][^\u0000-\u001F\u007F-\u009F\s:*\\#]*$/.test(path)) return false;
  if (/(^|[/?])\.\.?([/?]|$)/.test(path)) return false;
  return staysInside("/" + path);
}

/**
 * The end a stream's answer means, when it is not a stream: a refused
 * read is any 4xx, an annex out of reach a 5xx (the serving side's 502
 * among them). Null for an answer the stream may read.
 * @param {number} status
 * @returns {"refused" | "down" | null}
 */
export function endOf(status) {
  if (status >= 400 && status < 500) return "refused";
  if (status < 200 || status >= 300) return "down";
  return null;
}

/**
 * Reads server-sent events from `lines` of text into `emit(name, data)`,
 * by the WHATWG rules the vendored kit's stream.js keeps (lines end in
 * a newline, a carriage return and a newline, or a carriage return
 * alone): data lines
 * joined by a newline, a blank line ends an event, an event with no data
 * is dropped, a comment is skipped, an event with no name is "message".
 * @param {(name: string, data: string) => void} emit
 * @returns {(line: string) => void}
 */
export function sseReader(emit) {
  /** @type {string | null} */
  let data = null;
  let name = "";
  return (line) => {
    if (line === "") {
      if (data !== null) emit(name || "message", data);
      data = null;
      name = "";
      return;
    }
    if (line.startsWith(":")) return;
    const at = line.indexOf(":");
    const field = at < 0 ? line : line.slice(0, at);
    let value = at < 0 ? "" : line.slice(at + 1);
    if (value.startsWith(" ")) value = value.slice(1);
    if (field === "data") data = data === null ? value : data + "\n" + value;
    else if (field === "event") name = value;
  };
}

/**
 * Opens one subscribe's stream on the annex and tells the view of it
 * through `send`: an `event` per server-sent event, with the name and the
 * data as the annex sent them, and one `end` when it stops. Returns the
 * host's close, which ends the stream as "closed" (a new load, the view
 * gone). Nothing else ever comes after the end.
 * @param {typeof fetch} fetchHere @param {string} base
 * @param {{ id?: unknown, path?: unknown }} ask
 * @param {(m: object) => void} send
 * @returns {() => void}
 */
export function relaySubscribe(fetchHere, base, ask, send) {
  const id = typeof ask.id === "string" ? ask.id : "";
  let over = false;
  /** @param {string} why */
  const end = (why) => {
    if (over) return;
    over = true;
    send(endMessage(id, why));
  };
  const out = new AbortController();
  if (!STREAM_ID.test(id) || !streamPathFits(ask.path)) {
    end("refused");
    return () => {};
  }
  void (async () => {
    /** @type {Response} */
    let r;
    try {
      r = await fetchHere(base + "/" + ask.path, { method: "GET", headers: { accept: "text/event-stream" }, signal: out.signal });
    } catch {
      end(out.signal.aborted ? "closed" : "down");
      return;
    }
    const not = endOf(r.status);
    const type = String(r.headers?.get?.("content-type") || "");
    if (not !== null || !r.body || !type.startsWith("text/event-stream")) {
      try { await r.body?.cancel(); } catch { /* already done */ }
      end(not ?? "refused");
      return;
    }
    const line = sseReader((name, data) => {
      if (!over && EVENT_NAME.test(name)) send(eventMessage(id, name, data));
    });
    const decoder = new TextDecoder();
    let rest = "";
    try {
      const reader = r.body.getReader();
      for (;;) {
        const { done, value } = await reader.read();
        if (over) break;
        rest += done ? decoder.decode() : decoder.decode(value, { stream: true });
        // A line ends at CRLF, LF or a bare CR, as the kit's stream.js
        // reads it; a CR at the end may be the first half of a CRLF.
        const parts = rest.split(/\r\n|\r(?!$)|\n/);
        rest = parts.pop() ?? "";
        for (const l of parts) line(l);
        if (done) {
          if (rest.endsWith("\r")) line(rest.slice(0, -1));
          break;
        }
      }
      end(out.signal.aborted ? "closed" : "lost");
    } catch {
      end(out.signal.aborted ? "closed" : "lost");
    }
  })();
  return () => {
    if (over) return;
    out.abort();
    end("closed");
  };
}

/**
 * One event of a stream, as the wire has it.
 * @param {string} id @param {string} name @param {string} data
 */
export function eventMessage(id, name, data) {
  return { type: "event", v: 1, id, name, data };
}

/**
 * The end of a stream, as the wire has it.
 * @param {string} id @param {string} why
 */
export function endMessage(id, why) {
  return { type: "end", v: 1, id, why };
}
