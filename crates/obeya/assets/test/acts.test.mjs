// The person's message (obeya-acts.render.js, say) against a stand-in
// fetch: a send the server failed may still have kept the line, so the
// chat is read again before the person can send it twice. The library
// reads the document when it loads, so a bare one stands in for it.
import { test, beforeEach } from "node:test";
import assert from "node:assert/strict";

globalThis.document = /** @type {any} */ ({ createTreeWalker: () => ({}), createElement: () => ({ content: { textContent: "" }, innerHTML: "" }) });

const { say } = await import("../obeya-acts.render.js");
const { ask } = await import("../obeya-routes.js");
const { resetPage } = await import("../kit/state.js");
const { usePage } = await import("../obeya-page.state.js");
const { DOWN } = await import("../obeya-text.js");
const { flush } = await import("../kit/vendor/solid.js");

/** @type {(init: any) => Response} */
let answer = () => new Response("{}", { status: 200 });
globalThis.fetch = /** @type {any} */ (async (/** @type {string} */ _url, /** @type {any} */ init) => answer(init));
const json = (status, body) => () => new Response(JSON.stringify(body), { status });

const CHAT = { cid: "dk4m6de2h", title: "Dark mode", kind: "chat", version: 3, at: 0, busy: false, pinned: false, ticket: null };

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
  return { P, did };
}

beforeEach(() => { resetPage(); });

test("say: a server that failed may have kept the line, so the chat is read again", async () => {
  const { P, did } = pageWith();
  answer = json(502, {});
  await say(P, "on track");
  assert.deepEqual(did, ["reload", "box: on track", "toast: " + DOWN]);
});

test("say: a refused line or one never sent is put back without a read", async () => {
  for (const [a, said] of [[json(400, { error: "The message is empty." }), "The message is empty."], [() => { throw new TypeError("offline"); }, DOWN]]) {
    resetPage();
    const { P, did } = pageWith();
    answer = /** @type {any} */ (a);
    await say(P, "on track");
    assert.deepEqual(did, ["box: on track", "toast: " + said]);
  }
});

test("say: a line the server took is not read again", async () => {
  const { P, did } = pageWith();
  answer = json(200, { line: { seq: 1, at: 0, who: "person", text: "on track" }, version: 4 });
  await say(P, "on track");
  assert.deepEqual(did, []);
});
