// What the server tells the person besides its answer: the side says it in
// the place of an empty list of chats, and a press says it in the place of
// the page's own words. The window is the oracle's jsdom, as
// in view.test.mjs; where the oracle has not been installed these tests say
// so and stay aside.
import { createRequire } from "node:module";
import test from "node:test";
import assert from "node:assert/strict";

const requireFromOracle = createRequire(new URL("../prototype/oracle/package.json", import.meta.url));
let JSDOM = null;
try {
  JSDOM = requireFromOracle("jsdom").JSDOM;
} catch {
  // A room run on a bare checkout has no window to borrow.
}
if (!JSDOM && process.env.CI) throw new Error("the oracle's jsdom is not installed, and under CI these tests must run");
const skip = JSDOM ? false : "the oracle is not installed";

const PAGE = `<!doctype html><html><head><base href="/app/"></head><body>
<div id="obeya-attn"></div><span id="obeya-attn-n"></span><div id="obeya-chats"></div><div id="obeya-epics"></div>
</body></html>`;

const NOTICE = "Chats from before 26 December 2026 no longer open by themselves. If you miss some, ask whoever runs Obeya.";

/** What the chats pane says for the state's `chats` and `notice`. */
async function pane(chats, notice) {
  const w = new JSDOM(PAGE, { url: "http://127.0.0.1:9/app/", pretendToBeVisual: true }).window;
  for (const k of ["window", "document", "Node", "Element", "HTMLElement", "DocumentFragment", "Text", "Comment", "SVGElement", "MutationObserver", "Event", "MouseEvent"]) {
    globalThis[k] = w[k] ?? w;
  }
  const side = await import(new URL("../dist/view/side.js", import.meta.url).href);
  side.forgetWorld();
  const body = { login: "ana", readable: true, chats, pins: [], anchors: { tasks: false, milestones: false }, recent: [], notice };
  const get = async (path) => (path === "/state" ? { ok: true, status: 200, body } : { ok: false, status: 404, body: null });
  side.mountSide({ document: w.document, store: { state: { phase: "ready", needs: [], login: "ana" } }, source: { get, request: get }, toast() {}, confirm: async () => false });
  const el = w.document.getElementById("obeya-chats");
  const end = Date.now() + 2000;
  const pause = () => new Promise((r) => setTimeout(r, 10));
  do await pause();
  while ((side.world.state !== "ready" || el.querySelector(".obeya-skel")) && Date.now() < end);
  return el.textContent.trim();
}

test("an empty list of chats says what the server says of it", { skip }, async () => {
  assert.equal(await pane([], NOTICE), NOTICE);
  assert.equal(await pane([], undefined), "");
  assert.equal(await pane([], { html: "x" }), "", "words alone are shown");
});

test("a list with a chat in it says nothing besides", { skip }, async () => {
  const said = await pane([{ cid: "dk4", title: "Dark mode", kind: "epic", ticket: 421, at: Date.now() }], NOTICE);
  assert.ok(said.includes("Dark mode") && !said.includes("no longer open"), said);
});

const LEFT = "The chat is removed. A safety copy may still hold it until 25 January.";

test("an answer's own words of what is done go before the page's", async () => {
  const { doneOf } = await import(new URL("../dist/view/text.js", import.meta.url).href);
  const of = (body) => doneOf({ ok: true, status: 200, body }, "Done.");
  assert.equal(of({ removed: true, notice: LEFT }), LEFT);
  for (const body of [{ removed: true }, { notice: "" }, { notice: 5 }, null]) assert.equal(of(body), "Done.");
});

test("a clearing and a chat removed in the side say what the server says", { skip }, async () => {
  const { openPage, part } = await import("./u8-page.mjs");
  const body = { notice: LEFT };
  const chat = { cid: "k3m9x2a7b", title: "Dark mode", kind: "ticket", ticket: 421, at: Date.now() };
  const state = { login: "ana", factory: "acme-web", toured: true, readable: true, chats: [chat], pins: [], recent: [], needs: [] };
  const page = await openPage({
    "GET /state": { body: state },
    "POST /history/clear": { body },
    "DELETE /chats/k3m9x2a7b": { body },
  });
  const { askPurge } = await part("account");
  assert.equal(await askPurge(page.ctx), true);
  assert.deepEqual(page.toasts, [LEFT]);

  const side = await part("side");
  side.forgetWorld();
  const pane = page.d.getElementById("obeya-chats") ?? page.d.body.appendChild(Object.assign(page.d.createElement("div"), { id: "obeya-chats" }));
  if (!page.d.getElementById("obeya-attn")) page.d.body.appendChild(Object.assign(page.d.createElement("div"), { id: "obeya-attn" }));
  side.mountSide(page.ctx);
  await page.settled(60);
  pane.querySelector(".obeya-x").click();
  await page.settled(60);
  assert.deepEqual(page.toasts, [LEFT, LEFT]);
  assert.equal(side.world.chats.length, 0, "the chat is gone from the side");
});
