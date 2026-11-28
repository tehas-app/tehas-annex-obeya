// The person's message (obeya-acts.render.js, say) against a stand-in
// fetch: a send the server failed may still have kept the line, so the
// chat is read again before the person can send it twice. A stale answer
// is sent once more with the server's version; a second one fails closed,
// as a down answer does. And a release moved (shift): the ticket view
// closes only once the move is made, and only while the person is still
// on it; a view changed or closed meanwhile keeps what was done. The library
// reads the document when it loads, so a bare one stands in for it.
import { test, beforeEach } from "node:test";
import assert from "node:assert/strict";

globalThis.document = /** @type {any} */ ({ createTreeWalker: () => ({}), createElement: () => ({ content: { textContent: "" }, innerHTML: "" }) });

const { move, say, shift, told } = await import("../obeya-acts.render.js");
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
  const busy = () => { flush(); return store.state.chats.find((c) => c.cid === CHAT.cid)?.busy; };
  return { P, did, busy };
}

const STALE = "This chat changed in another window. It is shown as it is now.";
const stale = (version) => json(409, { error: STALE, stale: true, version });

/** Answers in turn, and the version each send carried. @param {((init: any) => Response)[]} xs */
function inTurn(xs) {
  /** @type {number[]} */
  const versions = [];
  answer = (init) => { versions.push(JSON.parse(init.body).version); const x = xs.shift(); if (!x) throw new Error("asked once too often"); return x(init); };
  return { versions, left: () => xs.length };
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

test("say: two stale answers in a row fail closed, as a down one does", async () => {
  const { P, did, busy } = pageWith();
  const sent = inTurn([stale(4), stale(5)]);
  await say(P, "on track");
  assert.deepEqual(sent.versions, [3, 4]);
  assert.equal(busy(), false);
  assert.deepEqual(did, ["reload", "box: on track", "toast: " + STALE]);
});

test("say: one stale answer, then a good one, sends the line once more and once only", async () => {
  const { P, did, busy } = pageWith();
  const sent = inTurn([stale(4), json(200, { line: { seq: 1, at: 0, who: "person", text: "on track" }, version: 5 })]);
  await say(P, "on track");
  assert.deepEqual(sent.versions, [3, 4]);
  assert.equal(sent.left(), 0);
  assert.notEqual(busy(), false, "the chat stays busy while the helper answers");
  assert.deepEqual(did, []);
});

/** A page with #455's chat in view under its ticket view, for a move; or a draft that filed #455. */
function viewWith(draft = false) {
  const store = usePage(), c = draft ? { ...CHAT, kind: "wizard", filed: 455 } : { ...CHAT, ticket: 455 };
  store.actions.patch({ chats: [c], sheet: { kind: "ticket", plan: null, want: false, save: "idle" } });
  store.actions.cur({ cid: c.cid, n: draft ? null : 455, chat: c, lines: [] });
  flush();
  /** @type {string[]} */
  const did = [];
  const P = /** @type {any} */ ({
    S: () => store.state, ask, here: new Map(), releasesNow: () => null,
    set: (/** @type {any} */ p) => { store.actions.patch(p); flush(); },
    toast: (/** @type {string} */ t) => did.push("toast: " + t),
    loadReleases: async () => { did.push("releases read"); },
    closeSheet: () => did.push("view closed"),
    openTicket: (/** @type {number} */ n) => did.push("opened #" + n),
  });
  return { P, did, store };
}

/** Once the close, which waits for the move's writes, has had its turn. */
const closed = () => new Promise((r) => setTimeout(r));

test("shift: a move refused, or one the server failed, leaves the ticket view open with its toast", async () => {
  for (const [a, said] of [[json(409, { error: "The board has changed." }), "The board has changed."], [json(502, {}), DOWN]]) {
    resetPage();
    const { P, did, store } = viewWith();
    answer = /** @type {any} */ (a);
    await shift(P, { issue: 455 }, "next", -1);
    await closed();
    assert.deepEqual(did, ["toast: " + said, "releases read"]);
    assert.equal(store.state.sheet?.kind, "ticket");
  }
});

test("shift: a move made closes the ticket view it came from, never pulling back a person who went to another chat", async () => {
  /** @type {[any, string[]][]} */
  const cases = [[null, ["toast: Moved.", "view closed"]], [{ cid: "other", n: 421, chat: null, lines: [] }, ["toast: Moved."]]];
  for (const [away, want] of cases) {
    resetPage();
    const { P, did, store } = viewWith();
    const ok = () => new Response(JSON.stringify({ said: "Moved." }), { status: 200 });
    // The person opens another chat while the move is on its way.
    answer = (init) => init?.method !== "POST" || !away ? ok() : /** @type {any} */ (new Promise((r) => setTimeout(() => {
      store.actions.cur(away);
      flush();
      r(ok());
    }, 0)));
    await shift(P, { issue: 455 }, "next", -1);
    await closed();
    assert.deepEqual(did, want);
  }
});

test("shift: a move from the ticket view a filed draft opens closes it and stays in the draft", async () => {
  const { P, did } = viewWith(true);
  answer = () => new Response(JSON.stringify({ said: "Moved." }), { status: 200 });
  await shift(P, { issue: 455 }, "next", -1);
  await closed();
  assert.deepEqual(did, ["toast: Moved.", "view closed"]);
});

/** A move answered once `meanwhile` has changed the page, as the person may while it is on its way. @param {() => void} meanwhile */
const movedAfter = (meanwhile) => (/** @type {any} */ init) => init?.method !== "POST" ? new Response("{}") : /** @type {any} */ (new Promise((r) => setTimeout(() => {
  meanwhile();
  flush();
  r(new Response(JSON.stringify({ said: "Moved." }), { status: 200 }));
}, 0)));

test("move: a view changed while the move is on its way keeps the change once the move is saved", async () => {
  for (const kind of ["ticket", "milestones"]) {
    resetPage();
    const { P, store } = viewWith();
    store.actions.patch({ sheet: { kind, plan: null, want: false, save: "idle" } });
    flush();
    answer = movedAfter(() => store.actions.patch({ sheet: { kind, plan: null, want: true, save: "saving" } }));
    await (kind === "ticket" ? shift : move)(P, { issue: 455 }, "next", -1);
    await closed();
    flush();
    assert.deepEqual(store.state.sheet, { kind, plan: null, want: true, save: "saved" }, kind);
  }
});

test("move: a view closed or given way while the move is on its way is not brought back", async () => {
  for (const [kind, then] of [["ticket", null], ["milestones", null], ["ticket", { kind: "commands" }]]) {
    resetPage();
    const { P, did, store } = viewWith();
    store.actions.patch({ sheet: { kind, plan: null, want: false, save: "idle" } });
    flush();
    answer = movedAfter(() => store.actions.patch({ sheet: then }));
    await (kind === "ticket" ? shift : move)(P, { issue: 455 }, "next", -1);
    await closed();
    flush();
    assert.deepEqual(store.state.sheet, then, kind);
    assert.deepEqual(did, ["toast: Moved."], "nothing is closed for it");
  }
});

test("shift: a view closed before the move is saved ends the wait, so a later view is never closed by it", async () => {
  const { P, did, store } = viewWith();
  // The person presses Escape while the move is on its way: the view is
  // gone when the move writes "saved", so nothing is saved into it.
  answer = movedAfter(() => store.actions.patch({ sheet: null }));
  await shift(P, { issue: 455 }, "next", -1);
  await closed();
  // Later, in the same chat: a new ticket view, and a move under the box that writes "saved" into it.
  did.length = 0;
  store.actions.patch({ sheet: { kind: "ticket", plan: null, want: false, save: "idle" } });
  flush();
  store.actions.patch({ sheet: { kind: "ticket", plan: null, want: false, save: "saved" } });
  flush();
  await closed();
  assert.deepEqual(did, []);
});

test("told: the news that brings the releases back tells no move, and later moves are told (OB-115)", () => {
  /** @type {string[]} */
  const did = [];
  const P = /** @type {any} */ ({ here: new Map(), there: new Map(), toast: (/** @type {string} */ t) => did.push(t) });
  const row = (/** @type {any} */ x) => /** @type {any} */ ({ n: 455, stage: "build", release: "current", hold: null, ...x });
  const lost = row({ release: null });
  // Unreadable before the news, read again after it.
  told(P, 455, lost, row({}), "row", true, false);
  assert.deepEqual(did, []);
  told(P, 455, lost, row({ hold: { by: "x" } }), "row", true, false);
  told(P, 455, lost, row({ stage: "stop" }), "row", true, false);
  told(P, 455, row({}), row({ release: "next" }), "row", false, false);
  assert.deepEqual(did, ["#455 is on hold, by someone.", "#455 moved to Stopped, by the factory.", "#455 moved to another release, by someone."]);
});
