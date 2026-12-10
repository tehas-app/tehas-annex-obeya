// The relay of the host element's annex channel (tehas-factory's
// api/plugin-view-*.schema.json, and industry's shell relay): the one
// module that turns a view's `request {id, method, path, body?}` into a
// call on the annex and back into a `response {id, status, body}`, or an
// `end {id, why}` when there is none to give. The oracle's fake host
// (built/page.mjs) and the plugin's relay tests (tests/f2.test.mjs) both
// ride this module, so the two cannot diverge on the wire. The view's
// side of the wire is src/view/source.ts.
//
// Pure by plain rule: no DOM, no clock, no server of its own. The caller
// hands the fetch, and under the kit's built driver that fetch is the
// driver's own, so the quiet waits count every relayed call. The other
// named outcome sits on the serving side (built/serve.mjs): a program out
// of reach answers 502 there.
//
// A path is relative to the annex's API root (API_ROOT here, `/api/` on
// the annex's site, where industry's relay sends it), never an address of
// its own, and never leaves that root. The second half is the stream: a
// view's `subscribe {id, path}` opens the annex's server-sent events, each
// comes back as `event {id, name, data}` and the stream's close as one
// `end {id, why}`. A refused read (a 4xx, or a path or id the contract
// refuses) ends with why "refused", an annex out of reach (no answer, or a
// 5xx) with "down", a stream the annex closed with "lost", and one the
// host closed with "closed". A call the relay could not make ends
// "refused" when the path or method was refused, and "down" when the
// annex was not reached.

/** The annex's API root, under the fixture's address. */
export const API_ROOT = "/api";

/** The most streams one load holds open at once (the relay contract). */
export const OPEN_STREAMS = 4;

/** The methods a view may ask the host to make for it. */
const METHODS = ["GET", "POST", "PUT", "PATCH", "DELETE"];

/**
 * Whether an address path stays inside the annex's API root, with no way
 * out. The guard reads the address the way the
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
  const at = new URL(API_ROOT + path, "http://x");
  return at.pathname.startsWith(API_ROOT + "/");
}

/**
 * Makes one call and answers with what came back: the status and the body
 * read as JSON, or as text when it is none. A call that never reached the
 * annex has no answer, only its why: "refused" for a method off the list
 * or a path that would leave the root, never made, and "down" for a call
 * that was made and not answered.
 * @param {typeof fetch} fetchHere @param {string} root
 * @param {{ method?: unknown, path?: unknown, body?: unknown }} ask
 * @returns {Promise<{ status: number, body: unknown } | { why: string }>}
 */
export async function relayCall(fetchHere, root, ask) {
  const method = String(ask.method || "GET").toUpperCase();
  if (!METHODS.includes(method) || !pathFits(ask.path)) return { why: "refused" };
  /** @type {RequestInit} */
  const init = { method };
  if (ask.body !== undefined) {
    init.body = JSON.stringify(ask.body);
    init.headers = { "content-type": "application/json" };
  }
  try {
    const r = await fetchHere(root + "/" + ask.path, init);
    const text = await r.text();
    let body = text;
    try {
      body = JSON.parse(text);
    } catch {
      // Text as it came.
    }
    return { status: r.status, body };
  } catch {
    return { why: "down" };
  }
}

/**
 * The answer's message: a response with the same id the call carried, or
 * the call's end when there is no response to give.
 * @param {{ id?: unknown }} ask @param {{ status: number, body: unknown } | { why: string }} made
 */
export function responseMessage(ask, made) {
  const id = typeof ask.id === "string" ? ask.id : "";
  if ("why" in made) return endMessage(id, made.why);
  return { type: "response", v: 1, id, status: made.status, body: made.body };
}

/** A stream's id and an event's name, as the contract has them. */
const STREAM_ID = /^[A-Za-z0-9_-]{1,32}$/;
const EVENT_NAME = /^[A-Za-z0-9._-]{1,64}$/;

/**
 * Whether a call's or a subscribe's path fits the contract and stays
 * under the root: relative (it starts with a letter or digit), no control
 * character, space, colon, star, backslash or hash, no dot segment, at
 * most 2048 long; then the guard of an address, read from the root.
 * @param {unknown} path
 */
function pathFits(path) {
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
  if (!STREAM_ID.test(id) || !pathFits(ask.path)) {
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
