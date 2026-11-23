// The page API (the spec, section 5): every route, method and body key of
// Obeya's own server, and the one client that asks them. A caller asks by
// name and branches on the answer's why, which MEANS in obeya-answers.js
// reads from the status; no caller reads the status itself.
import { press } from "./kit/press.js";
import { meaning, why } from "./obeya-answers.js";
import { DOWN } from "./obeya-text.js";

/** @typedef {import("./obeya-answers.js").Why} Why */
/** @typedef {{ status: number, body: any }} Reply */
/** @template [A=unknown] @typedef {{ ok: true, body: A } | { ok: false, why: Why, said: string, body: unknown }} Answer */

const ASK = { credentials: /** @type {RequestCredentials} */ ("same-origin"), headers: { accept: "application/json" } };

/** @type {() => void} */
let signIn = () => {};
/** What a 401 does: the page asks for a sign-in. @param {() => void} fn */
export const onSignIn = (fn) => { signIn = fn; };
/** A feed answered 401: the same sign-in. */
export const signInNeeded = () => signIn();

/** An answer's text as JSON, or null. @param {string} t */
const parse = (t) => { try { return JSON.parse(t); } catch (_) { return null; } };

/** The shell's data attributes (assets.rs). @param {Document} d */
const read = (d) => { const b = d.body.dataset; return { factory: b.obeyaFactory || "", landing: b.obeyaLanding || "", version: b.obeyaVersion || "", attachments: b.obeyaAttachments === "true", css: /** @type {Record<string, string>} */ (JSON.parse(b.obeyaCss || "{}")) }; };
const shells = new WeakMap();
/** The shell, read once for each document. @param {Document} d @returns {ReturnType<typeof read>} */
export const shell = (d) => shells.get(d) || shells.set(d, read(d)).get(d);

/** A feed's readers of the statuses that are data (obeya-answers.js), handed the body parsed. @param {Record<number, (b: unknown) => unknown>} a */
export const bodies = (a) => Object.fromEntries(Object.entries(a).map(([k, fn]) => [k, (/** @type {string} */ t) => fn(parse(t))]));

/** A path of the factory's: `/api/f/<factory><rest>`. @param {string} rest */
const at = (rest) => "/api/f/" + (globalThis.document?.body ? shell(globalThis.document).factory : "") + rest;

/** The feeds' and the live stream's paths. */
export const PATH = Object.freeze({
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
async function call(method, path, body) {
  let a;
  try {
    // As text: a 2xx whose body is not JSON keeps its status, with {}.
    const r = await press(path, { ...ASK, method, body, parse: "text" });
    const b = parse(r.data);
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
  return status >= 200 && status < 300 ? { ok: true, body: b } : { ok: false, why: meaning(name, status), said: why(b), body: b };
}

/** @param {string} cid @param {string} rest */
const chat = (cid, rest) => at("/chats/" + cid + rest);
/** @param {number} n @param {string} rest */
const ticket = (n, rest) => at("/t/" + n + rest);
/** @param {string} name */
const command = (name) => at("/commands/" + encodeURIComponent(name));

/**
 * A press on a ticket, in Obeya's terms. `offered` is a press the ticket's
 * view or the helper offered: it goes whole, with any other keys, as the
 * server sends it on (owner's call 2, docs/architecture.md "Found on the way").
 * @typedef {{ kind: "hold", reason: string } | { kind: "reply", text: string } | { kind: "answer", choice: string }
 *   | { kind: "close", reason: string, of: number | null, note: string | null } | { kind: "plan" }
 *   | { kind: "offered", act: { kind: string } & Record<string, unknown> }} Press
 */

/** The body of a press on a ticket. @param {Press} p */
function pressBody(p) {
  switch (p.kind) {
    case "hold": return { kind: p.kind, reason: p.reason };
    case "reply": return { kind: p.kind, text: p.text };
    case "answer": return { kind: p.kind, choice: p.choice };
    case "close": return { kind: p.kind, reason: p.reason, of: p.of, note: p.note };
    case "plan": return { kind: p.kind };
    default: return p.act;
  }
}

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
  /** @param {string} cid @param {number} seq @param {string} choice @param {number} version */
  choose: (cid, seq, choice, version) => go("choose", "POST", chat(cid, "/choose"), { seq, choice, version }),
  /** @param {string} cid @param {number} seq @param {number} version */
  pressLine: (cid, seq, version) => go("pressLine", "POST", chat(cid, "/press"), { seq, version }),
  /** The draft split, or kept as one. @param {string} cid @param {boolean} split @param {boolean[]} subs @param {number} version */
  draft: (cid, split, subs, version) => go("draft", "PATCH", chat(cid, "/draft"), { split, subs, version }),
  /** @param {string} cid @param {number} version */
  fileDraft: (cid, version) => go("fileDraft", "POST", chat(cid, "/draft/file"), { version }),
  /** @param {string} cid @param {number} version */
  keepDraft: (cid, version) => go("keepDraft", "POST", chat(cid, "/draft/keep"), { version }),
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
  /** @param {number} n @param {Press} p */
  act: (n, p) => go("act", "POST", ticket(n, "/act"), pressBody(p)),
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
  /** @param {boolean} tasks @param {boolean} milestones */
  anchors: (tasks, milestones) => go("anchors", "PUT", at("/anchors"), { tasks, milestones }),
  toured: () => go("toured", "POST", at("/toured"), {}),
  /** Without `shared`, the key is left out. @param {string} name @param {string} text @param {boolean} [shared] */
  addCommand: (name, text, shared) => go("addCommand", "POST", at("/commands"), { name, text, shared }),
  /** @param {string} name @param {boolean} shared */
  shareCommand: (name, shared) => go("shareCommand", "PATCH", command(name), { shared }),
  /** @param {string} name */
  removeCommand: (name) => go("removeCommand", "DELETE", command(name)),
});
