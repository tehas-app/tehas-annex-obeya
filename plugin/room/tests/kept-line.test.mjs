// A line kept for later is answered once its person is back: a page that
// opens a chat with one tells the annex that the chat was read, also when
// nothing in it is unread. The window is the oracle's jsdom, installed
// with the oracle (npm ci --ignore-scripts in prototype/oracle). Under CI
// a missing jsdom fails these tests; on a checkout of one's own without
// the oracle they say so and stay aside.
import { createRequire } from "node:module";
import test from "node:test";
import assert from "node:assert/strict";

const requireFromOracle = createRequire(new URL("../prototype/oracle/package.json", import.meta.url));
let JSDOM = null;
try {
  JSDOM = requireFromOracle("jsdom").JSDOM;
} catch {
  // Not installed: windowOr below says what that means here.
}

/** Whether the window is here to borrow; under CI it must be. @param {import("node:test").TestContext} t */
function windowOr(t) {
  if (JSDOM) return true;
  const why = "the oracle's jsdom is not installed here (npm ci --ignore-scripts in prototype/oracle)";
  if (process.env.CI) assert.fail(why + ", and under CI these tests must run");
  t.skip(why);
  return false;
}

const PAGE = `<!doctype html><html><head><base href="/app/"></head><body>
<div id="obeya-stream"></div><div id="obeya-thinking" hidden>One moment</div></body></html>`;

let w = null;
/** The chat's module under one window, moved to `path` first. @param {string} path */
async function at(path) {
  if (!w) {
    w = new JSDOM(PAGE, { url: "http://127.0.0.1:9/app/", pretendToBeVisual: true }).window;
    for (const k of ["window", "document", "Node", "Element", "HTMLElement", "DocumentFragment", "Text", "Comment", "SVGElement", "MutationObserver", "Event", "MouseEvent"]) globalThis[k] = w[k] ?? w;
  }
  w.history.replaceState(null, "", path);
  return import(new URL("../dist/view/chat.js", import.meta.url).href);
}

const tick = (ms = 10) => new Promise((r) => setTimeout(r, ms));

/** A source answered by `fn(method, path, body)`, keeping what it was asked; anything unanswered is a 404. */
function sourceBy(fn) {
  const asked = [];
  const source = {
    asked,
    request: async (method, path, body) => {
      asked.push(method + " " + path);
      const a = await fn(method, path, body === undefined ? undefined : JSON.parse(body));
      // A copy, as a network answer is: the chat may change what it holds.
      return a ? structuredClone(a) : { ok: false, status: 404, body: null };
    },
    get: (path) => source.request("GET", path),
  };
  return source;
}

/** Mounts the chat with `source`; the toasts and the room's writes are kept. */
function mount(mod, source) {
  const toasts = [];
  const patches = [];
  mod.mountChat({ document: w.document, store: { state: { login: "alice", phase: "ready", needs: [] }, actions: { patch: (p) => patches.push(p) } }, source, toast: (x) => toasts.push(x), confirm: async () => false });
  return { toasts, patches };
}

const CHAT = { cid: "dvedat2s9", helper: "Voikukka", title: "Due dates", kind: "wizard", ticket: null, version: 4 };

for (const [queued, told] of [["waiting", 1], ["answered", 0], [null, 0]]) {
  test("a chat with a line " + (queued ?? "not kept") + " is told as read " + told + " times as it opens", async (t) => {
    if (!windowOr(t)) return;
    const mod = await at("/app/c/dvedat2s9");
    const lines = [{ seq: 1, at: 1, who: "person", text: "Count it per account", queued }];
    const source = sourceBy((m, p) => {
      if (m === "GET" && p === "/chats/dvedat2s9") return { ok: true, status: 200, body: { chat: CHAT, lines, busy: false } };
    });
    mount(mod, source);
    for (let i = 0; i < 50 && !w.document.querySelector(".obeya-me"); i++) await tick();
    assert.ok(w.document.querySelector(".obeya-me"), "the line is drawn");
    await tick(50);
    assert.equal(source.asked.filter((x) => x === "POST /chats/dvedat2s9/read").length, told);
  });
}

test("the answer to a line kept for later shows on the page that opened the chat", async (t) => {
  if (!windowOr(t)) return;
  const mod = await at("/app/c/dvedat2s9");
  const line = (queued) => ({ seq: 1, at: 1, who: "person", text: "Count it per account", queued });
  let read = 0;
  const source = sourceBy((m, p) => {
    if (m === "POST" && p === "/chats/dvedat2s9/read") return (read = 1), { ok: true, status: 200, body: { ok: true } };
    if (m !== "GET" || p !== "/chats/dvedat2s9") return undefined;
    if (!read) return { ok: true, status: 200, body: { chat: CHAT, lines: [line("waiting")], busy: false } };
    const answer = read++ > 1 ? [{ seq: 2, at: 2, who: "helper", text: "It counts per account." }] : [];
    return { ok: true, status: 200, body: { chat: CHAT, lines: [line("answered"), ...answer], busy: !answer.length } };
  });
  mount(mod, source);
  const shown = () => w.document.getElementById("obeya-stream").textContent;
  for (let i = 0; i < 200 && !shown().includes("It counts per account."); i++) await tick();
  assert.ok(shown().includes("It counts per account."), shown());
  assert.equal(w.document.querySelector(".obeya-queued"), null);
});

test("a line that still waits as another turn ends is asked for again, and its answer shows", async (t) => {
  if (!windowOr(t)) return;
  const mod = await at("/app/c/dvedat2s9");
  const line = (queued) => ({ seq: 1, at: 1, who: "person", text: "Count it per account", queued });
  const answers = [];
  let gets = 0;
  const source = sourceBy((m, p) => {
    if (m === "POST" && p === "/chats/dvedat2s9/read") {
      // Refused its answer while the other turn runs: only the one after it is.
      if (gets > 1) answers.push({ seq: 2, at: 2, who: "helper", text: "It counts per account." });
      return { ok: true, status: 200, body: { ok: true } };
    }
    if (m !== "GET" || p !== "/chats/dvedat2s9") return undefined;
    gets++;
    return { ok: true, status: 200, body: { chat: CHAT, lines: [line(answers.length ? "answered" : "waiting"), ...answers.slice(0, 1)], busy: gets === 1 } };
  });
  mount(mod, source);
  const shown = () => w.document.getElementById("obeya-stream").textContent;
  for (let i = 0; i < 400 && !shown().includes("It counts per account."); i++) await tick();
  assert.ok(shown().includes("It counts per account."), shown());
});
