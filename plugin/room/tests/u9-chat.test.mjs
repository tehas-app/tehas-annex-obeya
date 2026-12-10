// The address across views, as the chat keeps it: a reload settles the
// address it opened at, so keys not known drop out. The window is the
// oracle's jsdom, installed with the oracle (npm ci in prototype/oracle);
// under CI a missing jsdom fails these tests, and on a checkout of one's
// own without the oracle they say so and stay aside.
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
  const why = "the oracle's jsdom is not installed here (npm ci in prototype/oracle)";
  if (process.env.CI) assert.fail(why + ", and under CI these tests must run");
  t.skip(why);
  return false;
}

const PAGE = `<!doctype html><html><head><base href="/app/"></head><body>
<button id="obeya-newchat" type="button"><span>+</span> New chat</button>
<div id="obeya-stream"></div><div id="obeya-thinking" hidden>One moment</div></body></html>`;

/** Opens a page at `at` under its base and mounts the chat on it, answered by `answer(path)`. */
async function openChat(at, answer = () => null) {
  const w = new JSDOM(PAGE, { url: "http://127.0.0.1:9/app" + at, pretendToBeVisual: true }).window;
  for (const k of ["window", "document", "Node", "Element", "HTMLElement", "DocumentFragment", "Text", "Comment", "SVGElement", "MutationObserver", "Event", "MouseEvent"]) globalThis[k] = w[k] ?? w;
  w.Element.prototype.scrollIntoView = function () {};
  const chat = await import(new URL("../dist/view/chat.js", import.meta.url).href);
  const asked = [];
  const source = {
    request: async (method, path) => {
      asked.push(method + " " + path);
      const a = answer(path);
      return a ? structuredClone(a) : { ok: false, status: 404, body: null };
    },
    get: (path) => source.request("GET", path),
  };
  const ctx = { document: w.document, store: { state: { login: "ana", phase: "ready", needs: [] }, actions: { patch() {} } }, source, toast() {}, confirm: async () => false };
  chat.mountChat(ctx);
  const route = () => w.location.pathname.slice(4) + w.location.search + w.location.hash;
  const until = async (cond, ms = 3000) => {
    const end = Date.now() + ms;
    for (;;) {
      const v = cond();
      if (v || Date.now() > end) return v;
      await new Promise((r) => setTimeout(r, 10));
    }
  };
  return { w, chat, asked, route, until };
}

test("a chat opened at an address with keys not known settles it in place (a reload lands on the same view)", async (t) => {
  if (!windowOr(t)) return;
  const { w, route } = await openChat("/t/431?view=nothing&x=1");
  assert.equal(route(), "/t/431", "the keys not known drop out");
  assert.equal(w.history.length, 1, "with no step of its own");
});

const EPIC = { cid: "dk4m6de2h", helper: "Lillukka", title: "Dark mode for the dashboard", kind: "epic", ticket: 421, version: 5 };
const LINES = [1, 2, 3].map((seq) => ({ seq, at: 1796773549056, who: seq === 2 ? "person" : "helper", text: "Line " + seq }));

test("a ticket's chat opened by its id is named by its ticket, its view and line kept, in place", async (t) => {
  if (!windowOr(t)) return;
  const { w, asked, route, until } = await openChat("/c/dk4m6de2h?view=ticket#m-3", (p) =>
    p === "/chats/dk4m6de2h" ? { ok: true, status: 200, body: { chat: EPIC, lines: LINES } } : null);
  assert.ok(await until(() => route() === "/t/421?view=ticket#m-3"), "the address names the ticket: " + route());
  assert.equal(w.history.length, 1, "with no step of its own, so back does not land on the id");
  await new Promise((r) => setTimeout(r, 50));
  assert.deepEqual(asked.filter((a) => a.startsWith("GET /t/") || a.startsWith("GET /chats/")), ["GET /chats/dk4m6de2h"], "and the chat is not read again by its ticket");
  assert.ok(w.document.querySelector(".obeya-found"), "the line the address names is still found");
});

test("a chat of one's own with no ticket keeps its id in the address", async (t) => {
  if (!windowOr(t)) return;
  const own = { cid: "sb9x4tk3q", helper: "Apila", title: "Search box for tickets", kind: "wizard", ticket: null, filed: null, version: 6 };
  const filed = { ...own, cid: "wk7r3p2tm", title: "Weekly report by email", filed: 436 };
  for (const c of [own, filed]) {
    const { route, until, asked } = await openChat("/c/" + c.cid + "?view=ticket", (p) =>
      p === "/chats/" + c.cid ? { ok: true, status: 200, body: { chat: c, lines: LINES } } : null);
    await until(() => asked.length > 0);
    await new Promise((r) => setTimeout(r, 50));
    assert.equal(route(), "/c/" + c.cid + "?view=ticket", c.title + " keeps its own address");
  }
});

test("a chat whose answer names a ticket that is no ticket's number keeps its id in the address and its lines", async (t) => {
  if (!windowOr(t)) return;
  for (const bad of [1.5, 1e10, Infinity, -3, 0]) {
    const c = { ...EPIC, ticket: bad };
    const { w, route, until, asked } = await openChat("/c/dk4m6de2h", (p) =>
      p === "/chats/dk4m6de2h" ? { ok: true, status: 200, body: { chat: c, lines: LINES } } : null);
    await until(() => asked.length > 0);
    await new Promise((r) => setTimeout(r, 100));
    assert.equal(route(), "/c/dk4m6de2h", String(bad) + " leaves the address reading the chat");
    assert.ok(w.document.querySelector("[data-obeya-seq]"), String(bad) + " leaves the chat's lines on screen");
  }
});

test("New chat makes the base the address again as a step of its own, and the chat on screen is the new one", async (t) => {
  if (!windowOr(t)) return;
  const own = { cid: "sb9x4tk3q", helper: "Apila", title: "Search box for tickets", kind: "wizard", ticket: null, filed: null, version: 6 };
  const { w, chat, route, until } = await openChat("/c/sb9x4tk3q?q=slow", (p) =>
    p === "/chats/sb9x4tk3q" ? { ok: true, status: 200, body: { chat: own, lines: LINES } } : null);
  await until(() => w.document.querySelector("[data-obeya-seq]"));
  w.document.getElementById("obeya-newchat").click();
  assert.equal(route(), "/", "the base, with no words of a search left in it");
  assert.equal(w.history.length, 2, "as a step of its own");
  assert.ok(await until(() => !w.document.querySelector("[data-obeya-seq]")), "the chat on screen is the new one");
  // Mounted again, the button starts one chat, not two steps.
  chat.mountChat({ document: w.document, store: { state: { login: "ana", phase: "ready", needs: [] }, actions: { patch() {} } }, source: { get: async () => ({ ok: false, status: 404, body: null }), request: async () => ({ ok: false, status: 404, body: null }) }, toast() {}, confirm: async () => false });
  w.history.pushState(null, "", "/app/c/sb9x4tk3q");
  const steps = w.history.length;
  w.document.getElementById("obeya-newchat").click();
  assert.equal(w.history.length, steps + 1, "a mount ended lets go of the button");
});
