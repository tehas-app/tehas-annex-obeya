// Reading the chats again after a clearing (U3): the search asks its
// words again, so no hit names a chat that is gone, in the results under
// the box or in a search list; reading again works before the side has
// mounted; and a forgotten world drops a read of the state sent before. The window is the
// oracle's jsdom, as in view.test.mjs; where the oracle has not been
// installed these tests say so and stay aside.
import { createRequire } from "node:module";
import test from "node:test";
import assert from "node:assert/strict";

const requireFromOracle = createRequire(new URL("../prototype/oracle/package.json", import.meta.url));
let JSDOM = null;
try {
  JSDOM = requireFromOracle("jsdom").JSDOM;
} catch {
  // The pages step installs the oracle; a room run on a bare checkout has no window to borrow.
}
const NO_WINDOW = "the oracle's jsdom is not installed here (npm ci in the oracle folder)";

const PAGE = `<!doctype html><html><head><base href="/app/"></head><body>
<header><nav>
<button id="obeya-tasks-btn" aria-expanded="false"></button><button id="obeya-milestones" aria-expanded="false"></button><button id="obeya-pins-btn" aria-expanded="false"></button>
</nav><div class="obeya-search" id="obeya-search"><input id="obeya-q"><div id="obeya-results" hidden></div></div></header>
<div id="obeya-dock" hidden></div><div id="obeya-scrim" hidden></div><div id="obeya-mega" hidden></div>
<div id="obeya-attn"></div><span id="obeya-attn-n"></span><div id="obeya-chats"></div><div id="obeya-epics"></div>
<p id="obeya-out">outside</p>
<dialog id="obeya-list"><h2 id="obeya-list-title"></h2><input id="obeya-list-filter"><button id="obeya-list-close"></button><div id="obeya-list-body"></div></dialog>
</body></html>`;

const TICKETS = [{ n: 421, title: "Dark mode for the dashboard", stage: "queue", kind: "queued", epic: null, release: "next" }];
const CHAT = { cid: "dk4", title: "Dark mode for the dashboard", kind: "epic", ticket: 421, pinned: false, at: Date.now() };

/** A source as the annex's sample: the search finds one message in each chat `w.chats` holds now; `w.reads` counts the /state reads. */
function source(w) {
  const answer = (path) => {
    if (path === "/state") {
      w.reads = (w.reads ?? 0) + 1;
      return { ok: true, status: 200, body: { login: "ana", readable: true, chats: w.chats, pins: [], anchors: { tasks: false, milestones: false }, recent: [] } };
    }
    if (path === "/tickets") return { ok: true, status: 200, body: { tickets: TICKETS, left_out: [], places_unread: false } };
    if (path === "/releases") return { ok: true, status: 200, body: { slots: [] } };
    if (path.startsWith("/search")) {
      w.searches = (w.searches ?? 0) + 1;
      const messages = w.chats.map((c) => ({ cid: c.cid, seq: 2, title: c.title, who: "@ana", snippet: "Is dark mode ready?", at: Date.now(), related: false }));
      return { ok: true, status: 200, body: { tickets: [], messages, places_unread: false } };
    }
    return { ok: false, status: 404, body: null };
  };
  return { get: async (path) => answer(path), request: async (_m, path) => answer(path) };
}

let opened = 0;
async function openRoom(at, w) {
  const dom = new JSDOM(PAGE, { url: "http://127.0.0.1:9/app" + at, pretendToBeVisual: true });
  const win = dom.window;
  for (const k of ["window", "document", "Node", "Element", "HTMLElement", "DocumentFragment", "Text", "Comment", "SVGElement", "MutationObserver", "Event", "MouseEvent"]) {
    globalThis[k] = win[k] ?? win;
  }
  const dlg = win.document.getElementById("obeya-list");
  dlg.showModal = () => dlg.setAttribute("open", "");
  dlg.close = () => { if (dlg.hasAttribute("open")) { dlg.removeAttribute("open"); dlg.dispatchEvent(new win.Event("close")); } };
  const part = (name) => import(new URL("../dist/view/" + name + ".js", import.meta.url).href + "?g" + ++opened);
  const side = await import(new URL("../dist/view/side.js", import.meta.url).href);
  side.forgetWorld();
  const ctx = { document: win.document, store: { state: { phase: "ready", needs: [], login: "ana" } }, source: source(w), toast() {}, confirm: async () => true };
  return { w: win, d: win.document, ctx, side, part };
}

const until = async (fn, ms = 2000) => {
  const end = Date.now() + ms;
  for (;;) {
    const v = fn();
    if (v || Date.now() > end) return v;
    await new Promise((r) => setTimeout(r, 10));
  }
};
const settle = () => new Promise((r) => setTimeout(r, 350));

// First, while the side of this module has never mounted.
test("reloadChats before the side has mounted still reads the chats again", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const w = { chats: [CHAT] };
  const { ctx, side } = await openRoom("/", w);
  await side.needState(ctx);
  assert.equal(side.world.chats.length, 1);
  w.chats = [];
  side.reloadChats();
  assert.ok(await until(() => w.reads === 2 && side.world.chats.length === 0), "the state is read again and the cleared chat is gone");
});

test("after a clearing, the open results ask again and no longer list the cleared chat's hit", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const w = { chats: [CHAT] };
  const { w: win, d, ctx, side, part } = await openRoom("/", w);
  side.mountSide(ctx);
  (await part("search")).mountSearch(ctx);
  const q = d.getElementById("obeya-q");
  q.value = "dark";
  q.dispatchEvent(new win.Event("input"));
  assert.ok(await until(() => d.querySelector("#obeya-results .obeya-hit")), "the hit shows");
  assert.ok(await until(() => d.querySelector("#obeya-chats .obeya-row")));
  w.chats = [];
  side.reloadChats();
  assert.ok(await until(() => !d.querySelector("#obeya-chats .obeya-row")), "the side follows");
  await settle();
  assert.equal(d.querySelectorAll("#obeya-results .obeya-hit").length, 0, "the hits follow");
  assert.match(d.getElementById("obeya-results").textContent, /Nothing found for/);
});

test("after a clearing, folded results come back asked again, not as they were", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const w = { chats: [CHAT] };
  const { w: win, d, ctx, side, part } = await openRoom("/", w);
  side.mountSide(ctx);
  (await part("search")).mountSearch(ctx);
  const q = d.getElementById("obeya-q");
  q.value = "dark";
  q.dispatchEvent(new win.Event("input"));
  assert.ok(await until(() => d.querySelector("#obeya-results .obeya-hit")));
  d.getElementById("obeya-out").dispatchEvent(new win.MouseEvent("click", { bubbles: true }));
  assert.equal(d.getElementById("obeya-results").hidden, true, "a click outside folds them");
  w.chats = [];
  side.reloadChats();
  await settle();
  assert.equal(d.getElementById("obeya-results").hidden, true, "a clearing does not unfold them");
  q.dispatchEvent(new win.Event("focus"));
  assert.equal(d.getElementById("obeya-results").hidden, false);
  await settle();
  assert.equal(d.querySelectorAll("#obeya-results .obeya-hit").length, 0, "the cleared chat's hit is not brought back");
});

test("after a clearing, an open search list asks again and drops the cleared chat's row", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const w = { chats: [CHAT] };
  const { d, ctx, side, part } = await openRoom("/?list=search&in=chats&q=dark", w);
  side.mountSide(ctx);
  (await part("list")).mountList(ctx);
  assert.ok(await until(() => d.querySelector("#obeya-list-body tbody tr")), "the row shows");
  w.chats = [];
  side.reloadChats();
  await settle();
  assert.equal(d.querySelectorAll("#obeya-list-body tbody tr").length, 0, "the list follows");
});

test("a search list closed before a clearing asks again when the same words open it", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const w = { chats: [CHAT] };
  const { d, ctx, side, part } = await openRoom("/?list=search&in=chats&q=dark", w);
  side.mountSide(ctx);
  (await part("list")).mountList(ctx);
  assert.ok(await until(() => d.querySelector("#obeya-list-body tbody tr")), "the row shows");
  d.getElementById("obeya-list-close").dispatchEvent(new MouseEvent("click", { bubbles: true }));
  assert.ok(await until(() => !d.getElementById("obeya-list").hasAttribute("open")), "the list closes");
  await settle();
  w.chats = [];
  side.reloadChats();
  assert.ok(await until(() => side.world.chats.length === 0), "the chats are read again");
  await settle();
  side.openList(d, { kind: "search", in: "chats" }, "dark");
  assert.ok(await until(() => d.getElementById("obeya-list").hasAttribute("open")), "the list opens again");
  await settle();
  assert.equal(w.searches, 2, "the words are asked again");
  assert.equal(d.querySelectorAll("#obeya-list-body tbody tr").length, 0, "no row names the cleared chat");
});

test("a row press keeps the list's address in the history, so back opens the list again", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const w = { chats: [CHAT] };
  const { w: win, d, ctx, side, part } = await openRoom("/?list=search&in=chats&q=dark", w);
  side.mountSide(ctx);
  (await part("list")).mountList(ctx);
  assert.ok(await until(() => d.querySelector("#obeya-list-body tbody tr")), "the row shows");
  d.querySelector("#obeya-list-body tbody tr").dispatchEvent(new win.MouseEvent("click", { bubbles: true }));
  assert.ok(await until(() => win.location.pathname.endsWith("/c/dk4")), "the row opens its chat");
  win.history.back();
  assert.ok(await until(() => win.location.search.includes("list=search")), "back reaches the list's address");
  assert.ok(await until(() => d.getElementById("obeya-list").hasAttribute("open")), "the list opens again");
});

test("a search list left by a row press asks again when back brings it after a clearing", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const w = { chats: [CHAT] };
  const { w: win, d, ctx, side, part } = await openRoom("/?list=search&in=chats&q=dark", w);
  side.mountSide(ctx);
  (await part("list")).mountList(ctx);
  assert.ok(await until(() => d.querySelector("#obeya-list-body tbody tr")), "the row shows");
  d.querySelector("#obeya-list-body tbody tr").dispatchEvent(new win.MouseEvent("click", { bubbles: true }));
  assert.ok(await until(() => !d.getElementById("obeya-list").hasAttribute("open")), "the row press leaves the list");
  await settle();
  w.chats = [];
  side.reloadChats();
  assert.ok(await until(() => side.world.chats.length === 0), "the chats are read again");
  await settle();
  win.history.back();
  assert.ok(await until(() => d.getElementById("obeya-list").hasAttribute("open")), "back opens the list");
  await settle();
  assert.equal(d.querySelectorAll("#obeya-list-body tbody tr").length, 0, "no row names the cleared chat");
});

test("forgetting the world lets go of the parts that followed a clearing", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const { side } = await openRoom("/", { chats: [] });
  let called = 0;
  side.onChatsAgain(() => called++);
  side.forgetWorld();
  side.reloadChats();
  assert.equal(called, 0, "a follower from before is not called");
});

test("forgetting the world drops a read of the state sent before it", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const w = { chats: [CHAT] };
  const { ctx, side } = await openRoom("/", w);
  let let_ = null;
  const plain = ctx.source;
  ctx.source = { request: plain.request, get: async (p) => { const a = await plain.get(p); if (p === "/state") await new Promise((r) => (let_ = r)); return a; } };
  void side.needState(ctx);
  await until(() => let_);
  side.forgetWorld();
  let_();
  await settle();
  assert.equal(side.world.chats.length, 0, "the old read is not applied");
  assert.equal(side.world.state, "idle");
});
