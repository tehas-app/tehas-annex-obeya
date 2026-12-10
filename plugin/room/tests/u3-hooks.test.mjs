// The hooks the tour and the account menu look up by name in the side
// and the menus (U3): showMega opens one menu or closes it, showSide
// shows the side or hides it, and reloadChats reads the chats again
// after a clearing. Each is found by its name on the module, as its
// caller finds it, and called once; none writes the address. The window
// is the oracle's jsdom, as in view.test.mjs; where the oracle has not
// been installed these tests say so and stay aside.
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
<header><button id="obeya-side-toggle" aria-expanded="false"></button><nav>
<button id="obeya-tasks-btn" aria-expanded="false"></button><button id="obeya-milestones" aria-expanded="false"></button><button id="obeya-pins-btn" aria-expanded="false"></button>
</nav></header>
<div id="obeya-dock" hidden></div><div id="obeya-scrim" hidden></div><div id="obeya-mega" hidden></div>
<aside id="obeya-side"><div id="obeya-attn"></div><span id="obeya-attn-n"></span><div id="obeya-chats"></div><div id="obeya-epics"></div></aside>
<dialog id="obeya-list"><h2 id="obeya-list-title"></h2><button id="obeya-list-close"></button><div id="obeya-list-body"></div></dialog>
</body></html>`;

const TICKETS = [{ n: 421, title: "Dark mode for the dashboard", stage: "queue", kind: "queued", epic: null, release: "next" }];
const CHAT = { cid: "dk4", title: "Dark mode for the dashboard", kind: "epic", ticket: 421, pinned: true, at: Date.now() };

/** A source as the annex's sample answers; `w.chats` may change between reads, `w.reads` counts the /state reads. */
function source(w) {
  const answer = (path) => {
    if (path === "/state") {
      w.reads = (w.reads ?? 0) + 1;
      return { ok: true, status: 200, body: { login: "ana", readable: true, chats: w.chats, pins: w.chats.map((c) => c.cid), anchors: { tasks: false, milestones: false }, recent: [] } };
    }
    if (path === "/tickets") return { ok: true, status: 200, body: { tickets: TICKETS, left_out: [], places_unread: false } };
    if (path === "/releases") return { ok: true, status: 200, body: { slots: [] } };
    return { ok: false, status: 404, body: null };
  };
  return { get: async (path) => answer(path), request: async (_m, path) => answer(path) };
}

let opened = 0;
async function openRoom(w) {
  const dom = new JSDOM(PAGE, { url: "http://127.0.0.1:9/app/", pretendToBeVisual: true });
  const win = dom.window;
  for (const k of ["window", "document", "Node", "Element", "HTMLElement", "DocumentFragment", "Text", "Comment", "SVGElement", "MutationObserver", "Event", "MouseEvent"]) {
    globalThis[k] = win[k] ?? win;
  }
  const part = (name) => import(new URL("../dist/view/" + name + ".js", import.meta.url).href + "?h" + ++opened);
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
/** The hook a caller finds by name on the module, or a failure that names it. */
const hook = (mod, name) => {
  const fn = mod[name];
  assert.equal(typeof fn, "function", name + " is exported by that name");
  return fn;
};
const expanded = (d) => ["obeya-tasks-btn", "obeya-milestones", "obeya-pins-btn"].map((id) => d.getElementById(id).getAttribute("aria-expanded"));

test("showMega found by name opens the menu it names, and with null closes it, writing no address", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const w = { chats: [CHAT] };
  const { w: win, d, ctx, part } = await openRoom(w);
  const mega = await part("mega");
  mega.mountMega(ctx);
  const showMega = hook(mega, "showMega");
  const at = win.location.href, steps = win.history.length;
  const box = d.getElementById("obeya-mega");
  showMega("tasks");
  assert.equal(box.hidden, false, "the region shows");
  assert.deepEqual(expanded(d), ["true", "false", "false"]);
  assert.ok(await until(() => box.querySelector(".obeya-mega-col")), "the Tasks menu is drawn");
  showMega("pins");
  showMega("pins");
  assert.equal(box.hidden, false, "naming the open menu again keeps it open");
  assert.deepEqual(expanded(d), ["false", "false", "true"]);
  assert.ok(await until(() => box.querySelector(".obeya-pin-card")), "the Pins menu is drawn");
  showMega(null);
  assert.equal(box.hidden, true, "null closes the region");
  assert.deepEqual(expanded(d), ["false", "false", "false"]);
  assert.equal(box.childElementCount, 0);
  assert.equal(win.location.href, at, "no address written");
  assert.equal(win.history.length, steps, "no step pushed");
});

test("showSide found by name shows the side and hides it, writing no address", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const { w: win, d, ctx, side } = await openRoom({ chats: [CHAT] });
  side.mountSide(ctx);
  const showSide = hook(side, "showSide");
  const at = win.location.href, steps = win.history.length;
  const toggle = d.getElementById("obeya-side-toggle");
  showSide(true);
  assert.equal(d.body.classList.contains("obeya-side-open"), true);
  assert.equal(toggle.getAttribute("aria-expanded"), "true");
  showSide(false);
  assert.equal(d.body.classList.contains("obeya-side-open"), false);
  assert.equal(toggle.getAttribute("aria-expanded"), "false");
  assert.equal(win.location.href, at, "no address written");
  assert.equal(win.history.length, steps, "no step pushed");
});

test("reloadChats found by name reads the chats again, so a cleared chat leaves the side", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const w = { chats: [CHAT] };
  const { w: win, d, ctx, side } = await openRoom(w);
  side.mountSide(ctx);
  assert.ok(await until(() => d.querySelector("#obeya-chats .obeya-row")), "the chat shows first");
  const reloadChats = hook(side, "reloadChats");
  const at = win.location.href, reads = w.reads;
  w.chats = [];
  reloadChats();
  assert.ok(await until(() => w.reads === reads + 1 && !d.querySelector("#obeya-chats .obeya-row, #obeya-chats .obeya-skel-wrap")), "the cleared chat is gone once read again");
  assert.equal(w.reads, reads + 1, "one read of the state");
  assert.equal(win.location.href, at, "no address written");
});

test("showMega for a menu whose part has not said how it draws opens the region and says so", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const { w: win, d, ctx, part } = await openRoom({ chats: [CHAT] });
  const mega = await part("mega");
  mega.mountMega(ctx);
  const showMega = hook(mega, "showMega");
  const at = win.location.href;
  const box = d.getElementById("obeya-mega");
  showMega("milestones");
  assert.equal(box.hidden, false, "the region shows, never a silent nothing");
  assert.deepEqual(expanded(d), ["false", "true", "false"]);
  assert.equal(box.querySelector(".obeya-empty")?.textContent, "The Milestones menu is not there.");
  showMega(null);
  assert.equal(box.hidden, true);
  assert.equal(win.location.href, at, "no address written");
});

test("reloadChats is not undone by a read that was out before it", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const w = { chats: [CHAT] };
  const { d, ctx, side } = await openRoom(w);
  const plain = ctx.source;
  let letFirst = null;
  let first = true;
  ctx.source = {
    request: plain.request,
    get: async (path) => {
      const a = await plain.get(path);
      if (path === "/state" && first) {
        first = false;
        await new Promise((r) => (letFirst = r));
      }
      return a;
    },
  };
  side.mountSide(ctx);
  await until(() => letFirst);
  w.chats = [];
  hook(side, "reloadChats")();
  await until(() => d.querySelector("#obeya-chats") && !d.querySelector("#obeya-chats .obeya-skel-wrap"));
  letFirst();
  await new Promise((r) => setTimeout(r, 50));
  assert.equal(d.querySelector("#obeya-chats .obeya-row"), null, "the cleared chat stays gone");
});
