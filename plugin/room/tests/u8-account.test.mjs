// The account menu under the account button: what it offers, the purge
// it asks for first and makes through the factory's own route, and a
// sign out that is the host's in the embedded view, so it asks the annex
// nothing. The page is the oracle's jsdom (u8-page.mjs).
import test from "node:test";
import assert from "node:assert/strict";
import { openPage, part, windowOr } from "./u8-page.mjs";

const STATE = { login: "ana", factory: "acme-web", toured: true, chats: [{ draft: "none" }, { draft: "open" }, { draft: "filed" }], pins: [{}], recent: [{}, {}], needs: [] };

async function mounted(answers = {}) {
  const page = await openPage({ "GET /state": { body: STATE }, ...answers });
  const { mountAccount } = await part("account");
  mountAccount(page.ctx);
  await page.settled();
  return page;
}

test("the account button opens the menu with its items and the person's counts", async (t) => {
  if (!windowOr(t)) return;
  const p = await mounted();
  const btn = p.$("#obeya-user"), pop = p.$("#obeya-user-pop");
  assert.ok(pop.hidden, "the menu starts closed");
  btn.click();
  assert.equal(pop.hidden, false, "a press opens it");
  assert.equal(btn.getAttribute("aria-expanded"), "true");
  const items = p.$$(".obeya-up-item").map((b) => b.textContent);
  assert.deepEqual(items, ["Commands…", "Take the tour", "Clear my history…", "Sign out"]);
  assert.ok(p.$$(".obeya-up-item").every((b) => b.getAttribute("role") === "menuitem" && b.type === "button"));
  assert.equal(p.$(".obeya-up-head b").textContent, "@ana");
  assert.equal(p.$(".obeya-up-note").textContent, "3 chats and 2 recently opened tickets");
  p.d.body.click();
  assert.ok(pop.hidden, "a press outside closes it");
  assert.equal(btn.getAttribute("aria-expanded"), "false");
  btn.click();
  p.d.dispatchEvent(new p.w.KeyboardEvent("keydown", { key: "Escape" }));
  assert.ok(pop.hidden, "Escape closes it");
});

test("Clear my history asks first and clears this factory's history through the relay", async (t) => {
  if (!windowOr(t)) return;
  const p = await mounted({ "POST /history/clear": { body: { removed: { chats: 3, drafts: 0, pins: 1, recent: 2 } } } });
  p.$("#obeya-user").click();
  p.byText(".obeya-up-item", "Clear my history").click();
  await p.settled(60);
  const ask = p.confirms[0];
  assert.equal(ask.title, "Clear all your history?");
  assert.equal(ask.yes, "Clear all my history");
  assert.equal(ask.no, "Keep my history");
  assert.equal(ask.danger, true);
  assert.match(ask.what, /for @ana only: 3 chats, with everything said in them, 1 unfiled draft, 1 pinned chats, 2 recently opened tickets/);
  assert.match(ask.why, /None of this is part of any ticket or logbook/);
  const clear = p.asks.find((a) => a.path === "/history/clear");
  assert.ok(clear, "the clearing is asked of the factory's route");
  assert.equal(clear.method, "POST");
  assert.deepEqual(JSON.parse(clear.body), { confirm: "clear" });
  assert.ok(!p.asks.some((a) => /signout/.test(a.path)));
  assert.deepEqual(p.toasts, ["Your history is cleared. No ticket changed."]);
  const reads = p.asks.map((a) => a.path);
  assert.equal(reads.lastIndexOf("/state") > reads.indexOf("/history/clear"), true, "the state is read anew after it");
  assert.equal(reads.slice(0, reads.indexOf("/history/clear")).filter((x) => x === "/state").length >= 2, true, "and before the question, for counts as they are now");
});

test("kept history asks nothing of the annex, and a clearing out of reach says so", async (t) => {
  if (!windowOr(t)) return;
  const p = await mounted({ "POST /history/clear": { status: 0 } });
  p.ctx.yes = false;
  p.$("#obeya-user").click();
  p.byText(".obeya-up-item", "Clear my history").click();
  await p.settled(60);
  assert.ok(!p.asks.some((a) => a.path === "/history/clear"), "Keep my history clears nothing");
  p.ctx.yes = true;
  p.$("#obeya-user").click();
  p.byText(".obeya-up-item", "Clear my history").click();
  await p.settled(60);
  assert.deepEqual(p.toasts, ["Cannot read the factory now."]);
});

test("Sign out is the host's: it closes the menu and asks the annex nothing", async (t) => {
  if (!windowOr(t)) return;
  const p = await mounted();
  p.$("#obeya-user").click();
  await p.settled();
  const before = p.asks.length;
  p.byText(".obeya-up-item", "Sign out").click();
  await p.settled();
  assert.ok(p.$("#obeya-user-pop").hidden);
  assert.equal(p.asks.length, before);
  assert.equal(p.route(), "/");
});

test("Commands opens the Commands view by its address", async (t) => {
  if (!windowOr(t)) return;
  const p = await mounted();
  p.$("#obeya-user").click();
  p.byText(".obeya-up-item", "Commands").click();
  assert.equal(p.route(), "/?view=commands");
});

test("counts that could not be read are never shown as none, and a later open reads them again", async (t) => {
  if (!windowOr(t)) return;
  let up = false;
  const p = await mounted({ "GET /state": () => (up ? { body: STATE } : { status: 500, body: { error: "The store could not be read." } }) });
  p.$("#obeya-user").click();
  await p.settled();
  const note = p.$(".obeya-up-note").textContent;
  assert.doesNotMatch(note, /\b0 /, "no zero for what is unread");
  assert.equal(note, "Your chats and recently opened tickets could not be counted now.");
  p.byText(".obeya-up-item", "Clear my history").click();
  await p.settled(60);
  const what = p.confirms[0].what;
  assert.doesNotMatch(what, /\b0 /);
  assert.equal(what, "This removes, for @ana only: all your chats, with everything said in them, your unfiled drafts, your pinned chats and your recently opened tickets. How many could not be counted now.");
  up = true;
  p.$("#obeya-user").click();
  await p.settled();
  assert.equal(p.$(".obeya-up-note").textContent, "3 chats and 2 recently opened tickets", "a failed read is not kept for good");
});

test("the menu's counts are read as the menu opens, not only at load", async (t) => {
  if (!windowOr(t)) return;
  let chats = [{}];
  const p = await mounted({ "GET /state": () => ({ body: { ...STATE, chats } }) });
  chats = [{}, {}, {}, {}];
  p.$("#obeya-user").click();
  await p.settled();
  assert.equal(p.$(".obeya-up-note").textContent, "4 chats and 2 recently opened tickets");
});

test("every draft not filed yet is named before clearing, kept and unreadable ones too", async (t) => {
  if (!windowOr(t)) return;
  const chats = [{ draft: "kept" }, { draft: "kept" }, { draft: "unreadable" }, { draft: "none" }, { draft: "filed" }, { draft: "open" }];
  const p = await mounted({ "GET /state": { body: { ...STATE, chats } }, "POST /history/clear": { body: {} } });
  p.$("#obeya-user").click();
  p.byText(".obeya-up-item", "Clear my history").click();
  await p.settled(60);
  assert.match(p.confirms[0].what, /6 chats, with everything said in them, 4 unfiled drafts,/);
});

test("a read of the counts is not asked again while one is on its way, and its answer stands", async (t) => {
  if (!windowOr(t)) return;
  const p = await mounted();
  // The first read after mounting is slow and lost; any later one answers at once.
  let n = 0;
  p.ctx.source.get = (path) => {
    p.asks.push({ method: "GET", path });
    n++;
    if (n === 1) return new Promise((done) => setTimeout(() => done({ ok: false, status: 0, body: null }), 80));
    return Promise.resolve({ ok: true, status: 200, body: STATE });
  };
  const btn = p.$("#obeya-user");
  btn.click();
  btn.click();
  btn.click();
  p.byText(".obeya-up-item", "Clear my history").click();
  await p.settled(150);
  assert.equal(n, 1, "one read on its way serves every ask");
  assert.equal(p.confirms[0].what, "This removes, for @ana only: all your chats, with everything said in them, your unfiled drafts, your pinned chats and your recently opened tickets. How many could not be counted now.");
  const { personKnown } = await part("account");
  assert.equal(personKnown(p.ctx), null, "what is known is the last answer in");
  btn.click();
  await p.settled();
  assert.equal(n, 2, "once it is in, the next open reads again");
  assert.equal(p.$(".obeya-up-note").textContent, "3 chats and 2 recently opened tickets");
  assert.deepEqual(personKnown(p.ctx)?.chats?.length, 3);
});

test("the read after a clearing is sent after it, even with a read on its way", async (t) => {
  if (!windowOr(t)) return;
  let cleared = false;
  const BEFORE = { ...STATE, chats: [{ draft: "open" }, {}, {}], needs: [{ kind: "draft", cid: "c1", text: "a draft waits" }] };
  const AFTER = { ...STATE, chats: [], pins: [], recent: [], needs: [] };
  const p = await mounted();
  const asks = [];
  // The annex answers a read with what it holds when the read arrives.
  p.ctx.source.get = (path) => {
    const snap = cleared ? AFTER : BEFORE;
    asks.push("GET " + path + (cleared ? " after" : " before"));
    return new Promise((done) => setTimeout(() => done({ ok: true, status: 200, body: snap }), 100));
  };
  p.ctx.source.request = (m, path) => {
    asks.push(m + " " + path);
    return new Promise((done) => setTimeout(() => { cleared = true; done({ ok: true, status: 200, body: {} }); }, 50));
  };
  let yes;
  p.ctx.confirm = () => new Promise((r) => (yes = r));
  const acc = await part("account");
  p.$("#obeya-user").click();
  p.byText(".obeya-up-item", "Clear my history").click();
  await p.settled(150);
  yes(true);
  await p.settled(1);
  // The menu opens again while the clearing is on its way.
  p.$("#obeya-user").click();
  await p.settled(400);
  assert.ok(asks.lastIndexOf("GET /state after") > asks.indexOf("POST /history/clear"), "a read is sent after the clearing: " + JSON.stringify(asks));
  assert.deepEqual(p.ctx.store.state.needs, [], "the store hears the state as it is after the clearing");
  assert.equal(acc.personKnown(p.ctx)?.chats?.length, 0, "what is known is the state after the clearing");
  assert.equal(p.$(".obeya-up-note").textContent, "0 chats and 0 recently opened tickets", "the open menu says the counts after the clearing");
});
