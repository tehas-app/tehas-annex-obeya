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

/** Where the sample factory's annex answers, under the fixture's address. */
export const API_PREFIX = "/api/f/acme-web";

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
