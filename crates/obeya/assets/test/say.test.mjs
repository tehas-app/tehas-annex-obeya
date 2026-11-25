// The person's message (obeya-acts.render.js, say) against a stand-in
// fetch: a stale answer is sent once more with the server's version, and a
// second stale answer fails closed. The library reads the document when it
// loads, so a bare one stands in for it.
import { test, beforeEach } from "node:test";
import assert from "node:assert/strict";

globalThis.document = /** @type {any} */ ({ createTreeWalker: () => ({}), createElement: () => ({ content: { textContent: "" }, innerHTML: "" }) });

const { say } = await import("../obeya-acts.render.js");
const { ask } = await import("../obeya-routes.js");
const { resetPage } = await import("../kit/state.js");
const { usePage } = await import("../obeya-page.state.js");
const { flush } = await import("../kit/vendor/solid.js");

const STALE = "This chat changed in another window. It is shown as it is now.";
const CHAT = { cid: "dk4m6de2h", title: "Dark mode", kind: "chat", version: 3, at: 0, busy: false, pinned: false, ticket: null };

/** @type {{ status: number, body: unknown }[]} */
let answers = [];
/** @type {unknown[]} */
let sent = [];
globalThis.fetch = /** @type {any} */ (async (/** @type {string} */ _url, /** @type {any} */ init) => {
  sent.push(JSON.parse(init.body));
  const a = answers.shift();
  if (!a) throw new Error("asked once too often");
  return new Response(JSON.stringify(a.body), { status: a.status });
});
const stale = (version) => ({ status: 409, body: { error: STALE, stale: true, version } });

/** A page with the chat in view, and what it was asked to do. */
function pageWith() {
  const store = usePage();
  store.actions.patch({ chats: [CHAT] });
  store.actions.cur({ cid: CHAT.cid, chat: CHAT, lines: [] });
  flush();
  /** @type {string[]} */
  const did = [];
  const P = /** @type {any} */ ({
    S: () => store.state, ask,
    set: (/** @type {any} */ p) => { if (p.prefill) did.push("box: " + p.prefill.text); },
    toast: (/** @type {string} */ t) => did.push("toast: " + t),
    write: () => {},
    reloadChat: () => did.push("reload"),
  });
  const busy = () => { flush(); return store.state.chats.find((c) => c.cid === CHAT.cid)?.busy; };
  return { P, did, busy };
}

beforeEach(() => { resetPage(); sent = []; });

test("say: two stale answers in a row fail closed, the chat read again and the text back in the box", async () => {
  const { P, did, busy } = pageWith();
  answers = [stale(4), stale(5)];
  await say(P, "on track");
  assert.deepEqual(sent.map((b) => /** @type {any} */ (b).version), [3, 4]);
  assert.equal(busy(), false);
  assert.deepEqual(did, ["reload", "box: on track", "toast: " + STALE]);
});

test("say: one stale answer, then a good one, sends the line once more and once only", async () => {
  const { P, did, busy } = pageWith();
  answers = [stale(4), { status: 200, body: { line: { seq: 1, at: 0, who: "person", text: "on track" }, version: 5 } }];
  await say(P, "on track");
  assert.deepEqual(sent.map((b) => /** @type {any} */ (b).version), [3, 4]);
  assert.equal(answers.length, 0);
  assert.notEqual(busy(), false, "the chat stays busy while the helper answers");
  assert.deepEqual(did, []);
});
