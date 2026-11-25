// The page API's contract (obeya-routes.js): each ask sends the method,
// path and body bytes the page sent before it was named, every arm of the
// server's router (src/web/api.rs, read as text) has an ask or a path and
// every ask has an arm, and every ask reads its statuses through a row of
// MEANS (obeya-answers.js).
import { test, beforeEach } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const { ask, bodies, onPage, onSignIn, PATH, shell, signInNeeded } = await import("../obeya-routes.js");
// The page context the asks are given: a shell for factory acme.
onPage(/** @type {any} */ ({ body: { dataset: { obeyaFactory: "acme" } } }));
const { MEANS, RELEASES, STATE } = await import("../obeya-answers.js");
const { DOWN } = await import("../obeya-text.js");

const API = readFileSync(join(dirname(fileURLToPath(import.meta.url)), "..", "..", "src", "web", "api.rs"), "utf8");

/** @type {{ method: string, url: string, body: string | undefined }[]} */
let sent = [];
/** @type {() => Response} */
let answer = () => new Response("{}", { status: 200 });
globalThis.fetch = /** @type {any} */ (async (/** @type {string} */ url, /** @type {any} */ init) => {
  sent.push({ method: init.method, url, body: init.body });
  return answer();
});
beforeEach(() => { sent = []; answer = () => new Response("{}", { status: 200 }); });

const F = "/api/f/acme";
/**
 * Each ask with sample arguments, and what it sends: the bytes the page's
 * callers sent before the asks were named (obeya-acts.render.js,
 * obeya-page.js, obeya-debug.js, obeya-session.js, obeya-signin.js,
 * obeya-tour.js), keys in the same order.
 * @type {[string, () => Promise<any>, string, string, string | undefined][]}
 */
const ASKS = [
  ["signIn", () => ask.signIn("c0de", "v3r"), "POST", "/api/session", '{"code":"c0de","verifier":"v3r"}'],
  ["signOut", () => ask.signOut(), "POST", "/api/signout", "{}"],
  ["clearHistory", () => ask.clearHistory(), "POST", "/api/history/clear", '{"confirm":"clear"}'],
  ["newChat", () => ask.newChat(), "POST", F + "/chats", "{}"],
  ["chat", () => ask.chat("c1"), "GET", F + "/chats/c1", undefined],
  ["removeChat", () => ask.removeChat("c1", true, false), "DELETE", F + "/chats/c1", '{"log":true,"answers_ask":false}'],
  ["say", () => ask.say("c1", "hi", ["f1"], 3), "POST", F + "/chats/c1/say", '{"text":"hi","files":["f1"],"version":3}'],
  ["choose", () => ask.choose("c1", 4, "yes", 3), "POST", F + "/chats/c1/choose", '{"seq":4,"choice":"yes","version":3}'],
  ["pressLine", () => ask.pressLine("c1", 4, 3), "POST", F + "/chats/c1/press", '{"seq":4,"version":3}'],
  ["draft", () => ask.draft("c1", true, [true, false], 3), "PATCH", F + "/chats/c1/draft", '{"split":true,"subs":[true,false],"version":3}'],
  ["fileDraft", () => ask.fileDraft("c1", 3), "POST", F + "/chats/c1/draft/file", '{"version":3}'],
  ["keepDraft", () => ask.keepDraft("c1", 3), "POST", F + "/chats/c1/draft/keep", '{"version":3}'],
  ["pin", () => ask.pin("c1", true), "POST", F + "/chats/c1/pin", '{"on":true}'],
  ["markRead", () => ask.markRead("c1"), "POST", F + "/chats/c1/read", "{}"],
  ["upload", () => ask.upload("c1", "a.png", "AAAA"), "POST", F + "/chats/c1/files", '{"name":"a.png","data":"AAAA"}'],
  ["ticketChat", () => ask.ticketChat(431), "GET", F + "/t/431", undefined],
  ["sessionPage", () => ask.sessionPage(431), "GET", F + "/t/431/session", undefined],
  ["sessionPage", () => ask.sessionPage(431, 2048), "GET", F + "/t/431/session?offset=2048", undefined],
  ["act", () => ask.act(431, { kind: "hold", reason: "Waiting." }), "POST", F + "/t/431/act", '{"kind":"hold","reason":"Waiting."}'],
  ["act", () => ask.act(431, { kind: "reply", text: "Go on." }), "POST", F + "/t/431/act", '{"kind":"reply","text":"Go on."}'],
  ["act", () => ask.act(431, { kind: "answer", choice: "yes" }), "POST", F + "/t/431/act", '{"kind":"answer","choice":"yes"}'],
  ["act", () => ask.act(431, { kind: "close", reason: "duplicate", of: 12, note: null }), "POST", F + "/t/431/act", '{"kind":"close","reason":"duplicate","of":12,"note":null}'],
  ["act", () => ask.act(431, { kind: "plan" }), "POST", F + "/t/431/act", '{"kind":"plan"}'],
  ["act", () => ask.act(431, { kind: "offered", act: { kind: "top", text: "Move to the front", enabled: true, why: null } }), "POST", F + "/t/431/act", '{"kind":"top","text":"Move to the front","enabled":true,"why":null}'],
  ["comment", () => ask.comment(431, "Yes."), "POST", F + "/t/431/comment", '{"text":"Yes.","answers_ask":true}'],
  ["debug", () => ask.debug(431), "GET", F + "/t/431/debug", undefined],
  ["report", () => ask.report(431, { body: "out", instead: "b", title: "t", expected: "a" }), "POST", F + "/t/431/report", '{"title":"t","expected":"a","instead":"b","body":"out"}'],
  ["plan", () => ask.plan(), "POST", F + "/releases/plan", "{}"],
  ["apply", () => ask.apply({ at: 7 }), "POST", F + "/releases/apply", '{"basis":{"at":7}}'],
  ["moveUnit", () => ask.moveUnit({ issue: 431 }, "next", 2, "b1"), "POST", F + "/releases/move", '{"pin":{"issue":431},"to":"next","at":2,"basis":"b1"}'],
  ["prepare", () => ask.prepare("minor"), "POST", F + "/releases/prepare", '{"kind":"minor"}'],
  ["release", () => ask.release("minor"), "POST", F + "/releases/release", '{"kind":"minor"}'],
  ["search", () => ask.search("a b&c"), "GET", F + "/search?q=a%20b%26c", undefined],
  ["anchors", () => ask.anchors(true, false), "PUT", F + "/anchors", '{"tasks":true,"milestones":false}'],
  ["toured", () => ask.toured(), "POST", F + "/toured", "{}"],
  ["addCommand", () => ask.addCommand("ship", "Ship it.", true), "POST", F + "/commands", '{"name":"ship","text":"Ship it.","shared":true}'],
  ["addCommand", () => ask.addCommand("ship", "Ship it."), "POST", F + "/commands", '{"name":"ship","text":"Ship it."}'],
  ["shareCommand", () => ask.shareCommand("my cmd", false), "PATCH", F + "/commands/my%20cmd", '{"shared":false}'],
  ["removeCommand", () => ask.removeCommand("ship"), "DELETE", F + "/commands/ship", undefined],
];

/** The feeds' and the stream's paths, as the data module asks them. */
const PATHS = [
  [PATH.state(), F + "/state"], [PATH.tickets(), F + "/tickets"], [PATH.releases(), F + "/releases"], [PATH.view(431), F + "/t/431/view"], [PATH.live(), F + "/live"],
];

test("each ask sends today's method, path and body, byte for byte", async () => {
  for (const [name, run, method, url, body] of ASKS) {
    sent = [];
    await run();
    assert.deepEqual(sent, [{ method, url, body }], name);
  }
  for (const [got, want] of PATHS) assert.equal(got, want);
});

/**
 * The router's arms, read as text: `(&Method::X, ["a", b, ...])`, the
 * person's before `async fn factory` (under /api/), a factory's after it
 * (under /api/f/<f>/). A binding is any segment; `step @ ("x" | "y")` is
 * one of its words.
 */
function arms() {
  const cut = API.indexOf("async fn factory(");
  assert.ok(cut > 0, "the router's factory arms are found");
  return [...API.matchAll(/\(&Method::(\w+), \[([^\]]*)\]\)/g)].map((m) => {
    const segs = m[2] ? m[2].split(/,\s*(?![^(]*\))/).map((s) => s.trim()) : [];
    const words = segs.map((s) => {
      const lit = s.match(/^"([^"]*)"$/);
      if (lit) return [lit[1]];
      const alt = s.match(/@\s*\(([^)]*)\)/);
      return alt ? [...alt[1].matchAll(/"([^"]*)"/g)].map((w) => w[1]) : null;
    });
    return { method: m[1], factory: /** @type {number} */ (m.index) > cut, words, label: m[1] + " " + (/** @type {number} */ (m.index) > cut ? "f/<f>/" : "") + segs.join("/").replace(/"/g, "") };
  });
}

/** The arm a request lands on, or undefined. @param {ReturnType<typeof arms>} all @param {string} method @param {string} url */
function landing(all, method, url) {
  const path = url.split("?")[0];
  const factory = path.startsWith(F + "/");
  const rest = (factory ? path.slice(F.length + 1) : path.replace(/^\/api\//, "")).split("/");
  return all.find((a) => a.method === method && a.factory === factory && a.words.length === rest.length && a.words.every((w, i) => w === null || w.includes(rest[i])));
}

test("every arm of the router has an ask or a path, and every ask an arm", async () => {
  const all = arms();
  assert.ok(all.length > 30, "the arms are read");
  /** @type {Set<string>} */
  const hit = new Set();
  for (const [name, run] of ASKS) {
    sent = [];
    await run();
    const a = landing(all, sent[0].method, sent[0].url);
    assert.ok(a, name + " lands on an arm: " + sent[0].method + " " + sent[0].url);
    hit.add(a.label);
  }
  for (const [p] of PATHS) {
    const a = landing(all, "GET", p);
    assert.ok(a, p + " lands on an arm");
    hit.add(a.label);
  }
  // `GET /api/me` has no page caller; only the Rust tests ask it.
  assert.deepEqual(all.map((a) => a.label).filter((l) => !hit.has(l)), ["GET me"]);
  assert.ok(all.some((a) => a.label === 'POST f/<f>/releases/step @ (prepare | release)'), "the release step's words are read");
});

test("every ask has its row in MEANS, and no row is left over", () => {
  assert.deepEqual(Object.keys(ask).sort(), Object.keys(MEANS).sort());
  assert.deepEqual([...new Set(ASKS.map((a) => a[0]))].sort(), Object.keys(ask).sort(), "each ask is pinned above");
});

test("an answer is ok on 2xx, and otherwise says why", async () => {
  answer = () => new Response('{"chat":{}}', { status: 200 });
  assert.deepEqual(await ask.chat("c1"), { ok: true, body: { chat: {} } });
  answer = () => new Response('{"error":"That chat is gone."}', { status: 404 });
  assert.deepEqual(await ask.chat("c1"), { ok: false, why: "missing", said: "That chat is gone.", body: { error: "That chat is gone." } });
  answer = () => new Response('{"error":"Changed.","stale":true}', { status: 409 });
  assert.equal(/** @type {any} */ (await ask.apply("b")).why, "stale");
  assert.equal(/** @type {any} */ (await ask.say("c1", "x", [], 1)).why, "stale");
  assert.equal(/** @type {any} */ (await ask.pin("c1", true)).why, "refused");
  answer = () => new Response("{}", { status: 413 });
  assert.equal(/** @type {any} */ (await ask.upload("c1", "a", "b")).why, "too-big");
  answer = () => new Response("{}", { status: 400 });
  assert.equal(/** @type {any} */ (await ask.newChat()).why, "refused");
  answer = () => new Response("{}", { status: 502 });
  assert.deepEqual(await ask.plan(), { ok: false, why: "down", said: DOWN, body: {} });
  answer = () => { throw new TypeError("offline"); };
  assert.deepEqual(await ask.toured(), { ok: false, why: "unanswered", said: DOWN, body: { error: DOWN } });
});

test("a 401 asks for a sign-in, from an ask or a feed", async () => {
  let asked = 0;
  onSignIn(() => { asked++; });
  answer = () => new Response('{"error":"Sign in.","sign_in":true}', { status: 401 });
  assert.equal(/** @type {any} */ (await ask.search("x")).why, "sign-in");
  assert.equal(/** @type {any} */ (await ask.chat("c1")).why, "sign-in");
  signInNeeded();
  assert.equal(asked, 3);
  onSignIn(() => {});
});

test("a press's 2xx whose body is not JSON is a failure, never done", async () => {
  const presses = [() => ask.toured(), () => ask.say("c1", "hi", [], 1), () => ask.removeChat("c1", true, false), () => ask.draft("c1", false, [], 1), () => ask.anchors(true, true)];
  for (const text of ["", "ok", "<html>Bad gateway</html>", '{"said"', "null", "7"]) {
    answer = () => new Response(text, { status: 200 });
    for (const run of presses) assert.deepEqual(await run(), { ok: false, why: "down", said: DOWN, body: {} }, text);
  }
  answer = () => new Response("{}", { status: 200 });
  for (const run of presses) assert.deepEqual(await run(), { ok: true, body: {} });
});

test("a read's 2xx whose body is not JSON is unreadable, never an empty answer", async () => {
  const reads = [() => ask.chat("c1"), () => ask.ticketChat(431), () => ask.sessionPage(431), () => ask.debug(431), () => ask.search("x")];
  for (const text of ["", "ok", "<html>Bad gateway</html>", '{"chat"', "null", "7"]) {
    answer = () => new Response(text, { status: 200 });
    for (const read of reads) assert.deepEqual(await read(), { ok: false, why: "down", said: DOWN, body: {} }, text);
  }
  // Truly empty: JSON that holds nothing is an answer.
  answer = () => new Response("{}", { status: 200 });
  for (const read of reads) assert.deepEqual(await read(), { ok: true, body: {} });
  answer = () => new Response("[]", { status: 200 });
  assert.deepEqual(await ask.search("x"), { ok: true, body: [] });
});

test("the shell's settings are read once for each document, from its body", () => {
  const d = /** @type {any} */ ({ body: { dataset: { obeyaFactory: "f", obeyaLanding: "/f/f/t/3", obeyaVersion: "1.2", obeyaAttachments: "true", obeyaCss: '{"obeya-board":"obeya-board.0a1b.css"}' } } });
  const s = shell(d);
  assert.deepEqual(s, { factory: "f", landing: "/f/f/t/3", version: "1.2", attachments: true, css: { "obeya-board": "obeya-board.0a1b.css" } });
  d.body.dataset.obeyaFactory = "other";
  assert.equal(shell(d), s);
  assert.deepEqual(shell(/** @type {any} */ ({ body: { dataset: {} } })), { factory: "", landing: "", version: "", attachments: false, css: {} });
});

test("the page hands the asks its document: they are for its factory, and it gets the shell back", async () => {
  const d = /** @type {any} */ ({ body: { dataset: { obeyaFactory: "beta" } } });
  try {
    assert.equal(onPage(d), shell(d));
    assert.equal(PATH.state(), "/api/f/beta/state");
    await ask.newChat();
    assert.equal(sent[0].url, "/api/f/beta/chats");
  } finally {
    // Back to the file's factory even when a check fails, so one failure
    // does not spread to the tests after it.
    onPage(/** @type {any} */ ({ body: { dataset: { obeyaFactory: "acme" } } }));
  }
  assert.equal(PATH.state(), F + "/state");
});

test("a feed's readers of the statuses that are data are handed the body parsed, null when it is not JSON", () => {
  const releases = bodies(RELEASES), state = bodies(STATE);
  assert.deepEqual(Object.keys(releases), Object.keys(RELEASES));
  assert.deepEqual(releases[404](JSON.stringify({ error: "No releases.", planned: false })), { none: "No releases." });
  assert.deepEqual(releases[404]("not json"), { down: true, error: DOWN });
  assert.deepEqual(state[500](JSON.stringify({ error: "The store could not be read." })), { down: true, error: "The store could not be read." });
  assert.deepEqual(state[401](""), { down: true, signIn: true });
});
