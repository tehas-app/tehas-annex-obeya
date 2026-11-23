// The page API (the spec, section 5): every route, method and body key of
// Obeya's own server, and the one client that asks them. A caller asks by
// name and branches on the answer's why, which MEANS in obeya-answers.js
// reads from the status. While callers still write their own paths, the
// answers carry the status too, and the data module hands the client on.
import { press } from "./kit/press.js";
import { meaning, why } from "./obeya-answers.js";
import { DOWN } from "./obeya-text.js";

/** @typedef {import("./obeya-answers.js").Why} Why */
/** @typedef {{ status: number, body: any }} Reply */
/** @template [A=unknown] @typedef {{ ok: true, status: number, body: A } | { ok: false, status: number, why: Why, said: string, body: unknown }} Answer */

const ASK = { credentials: /** @type {RequestCredentials} */ ("same-origin"), headers: { accept: "application/json" } };

/** @type {() => void} */
let signIn = () => {};
/** What a 401 does: the page asks for a sign-in. @param {() => void} fn */
export const onSignIn = (fn) => { signIn = fn; };
/** A feed answered 401: the same sign-in. */
export const signInNeeded = () => signIn();

/** A path of the factory's: `/api/f/<factory><rest>`. @param {string} rest */
const at = (rest) => "/api/f/" + (globalThis.document?.body?.dataset.obeyaFactory || "") + rest;

/** The feeds' and the live stream's paths, and the factory's own, for callers that write theirs. */
export const PATH = Object.freeze({
  base: () => at(""),
  state: () => at("/state"),
  tickets: () => at("/tickets"),
  releases: () => at("/releases"),
  /** @param {number} n */
  view: (n) => at("/t/" + n + "/view"),
  live: () => at("/live"),
});

/**
 * One request to Obeya's server, as a kit press: its status and its JSON,
 * never thrown. A request that could not be made is status 0, with DOWN.
 * @param {string} method @param {string} path @param {unknown} [body]
 * @returns {Promise<Reply>}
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
    const err = /** @type {{ status?: unknown, data?: unknown }} */ (e);
    a = typeof err.status === "number" ? { status: err.status, body: err.data && typeof err.data === "object" ? err.data : {} } : { status: 0, body: { error: DOWN } };
  }
  if (a.status === 401) signIn();
  return a;
}

/**
 * Asks `name`'s route and reads its answer.
 * @param {string} name @param {string} method @param {string} path @param {unknown} [body]
 * @returns {Promise<Answer>}
 */
async function go(name, method, path, body) {
  const { status, body: b } = await call(method, path, body);
  return status >= 200 && status < 300 ? { ok: true, status, body: b } : { ok: false, status, why: meaning(name, status), said: why(b), body: b };
}

/** @param {string} cid @param {string} rest */
const chat = (cid, rest) => at("/chats/" + cid + rest);
/** @param {number} n @param {string} rest */
const ticket = (n, rest) => at("/t/" + n + rest);
/** @param {string} name */
const command = (name) => at("/commands/" + encodeURIComponent(name));

/**
 * A press on the chat in view: its fields, then the chat's version.
 * @param {string} name @param {string} method @param {string} rest
 */
const versioned = (name, method, rest) => /** @param {string} cid @param {Record<string, unknown>} b @param {number} version */ (cid, b, version) =>
  go(name, method, chat(cid, rest), { ...b, version });

/** The page API by name. */
export const ask = Object.freeze({
  /** @param {string} code @param {string} verifier */
  signIn: (code, verifier) => go("signIn", "POST", "/api/session", { code, verifier }),
  signOut: () => go("signOut", "POST", "/api/signout", {}),
  clearHistory: () => go("clearHistory", "POST", "/api/history/clear", { confirm: "clear" }),

  newChat: () => go("newChat", "POST", at("/chats"), {}),
  /** @param {string} cid */
  chat: (cid) => go("chat", "GET", chat(cid, "")),
  /** @param {string} cid @param {boolean} log @param {boolean} answersAsk */
  removeChat: (cid, log, answersAsk) => go("removeChat", "DELETE", chat(cid, ""), { log, answers_ask: answersAsk }),
  /** @param {string} cid @param {string} text @param {string[]} files @param {number} version */
  say: (cid, text, files, version) => go("say", "POST", chat(cid, "/say"), { text, files, version }),
  choose: versioned("choose", "POST", "/choose"),
  pressLine: versioned("pressLine", "POST", "/press"),
  draft: versioned("draft", "PATCH", "/draft"),
  fileDraft: versioned("fileDraft", "POST", "/draft/file"),
  keepDraft: versioned("keepDraft", "POST", "/draft/keep"),
  /** @param {string} cid @param {boolean} on */
  pin: (cid, on) => go("pin", "POST", chat(cid, "/pin"), { on }),
  /** @param {string} cid */
  markRead: (cid) => go("markRead", "POST", chat(cid, "/read"), {}),
  /** @param {string} cid @param {string} name @param {string} data */
  upload: (cid, name, data) => go("upload", "POST", chat(cid, "/files"), { name, data }),

  /** @param {number} n */
  ticketChat: (n) => go("ticketChat", "GET", ticket(n, "")),
  /** @param {number} n @param {number | null} [offset] */
  sessionPage: (n, offset) => go("sessionPage", "GET", ticket(n, "/session" + (offset == null ? "" : "?offset=" + offset))),
  /** @param {number} n @param {{ kind: string }} act */
  act: (n, act) => go("act", "POST", ticket(n, "/act"), act),
  /** @param {number} n @param {string} text */
  comment: (n, text) => go("comment", "POST", ticket(n, "/comment"), { text, answers_ask: true }),
  /** @param {number} n */
  debug: (n) => go("debug", "GET", ticket(n, "/debug")),
  /** @param {number} n @param {{ title: string, expected: string, instead: string, body: string }} r */
  report: (n, r) => go("report", "POST", ticket(n, "/report"), { title: r.title, expected: r.expected, instead: r.instead, body: r.body }),

  plan: () => go("plan", "POST", at("/releases/plan"), {}),
  /** @param {unknown} basis */
  apply: (basis) => go("apply", "POST", at("/releases/apply"), { basis }),
  /** @param {{ issue?: number, epic?: number }} pin @param {string} to @param {number} place @param {unknown} basis */
  moveUnit: (pin, to, place, basis) => go("moveUnit", "POST", at("/releases/move"), { pin, to, at: place, basis }),
  /** @param {string} kind */
  prepare: (kind) => go("prepare", "POST", at("/releases/prepare"), { kind }),
  /** @param {string} kind */
  release: (kind) => go("release", "POST", at("/releases/release"), { kind }),

  /** @param {string} q */
  search: (q) => go("search", "GET", at("/search?q=" + encodeURIComponent(q))),
  /** @param {Record<string, boolean>} anchors */
  anchors: (anchors) => go("anchors", "PUT", at("/anchors"), anchors),
  toured: () => go("toured", "POST", at("/toured"), {}),
  /** @param {{ name: string, text: string, shared?: boolean }} c */
  addCommand: (c) => go("addCommand", "POST", at("/commands"), c),
  /** @param {string} name @param {boolean} shared */
  shareCommand: (name, shared) => go("shareCommand", "PATCH", command(name), { shared }),
  /** @param {string} name */
  removeCommand: (name) => go("removeCommand", "DELETE", command(name)),
});
