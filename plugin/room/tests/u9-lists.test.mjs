// The address across views, as the lists keep it: a list opened names the
// order it shows, its sort and direction, as the prototype's address does,
// in place, so back from a row it opened lands on the same list in the
// same order. The window is the oracle's jsdom; where the oracle has not
// been installed these tests say so and stay aside, and under CI they fail.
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
<div id="obeya-attn"></div><span id="obeya-attn-n"></span><div id="obeya-chats"></div><div id="obeya-epics"></div>
<dialog id="obeya-list"><h2 id="obeya-list-title"></h2><input id="obeya-list-filter"><button id="obeya-list-close"></button><div id="obeya-list-body"></div></dialog>
</body></html>`;

const TICKETS = [
  { n: 421, title: "Dark mode for the dashboard", stage: "queue", kind: "queued", epic: null, release: "next" },
  { n: 440, title: "Footer overlaps the chat on phones", stage: "build", kind: "underway", epic: null, release: "current" },
];

/** Opens the page at `at` under its base, with the lists mounted on a source that answers as the sample does. */
async function openRoom(at) {
  const w = new JSDOM(PAGE, { url: "http://127.0.0.1:9/app" + at, pretendToBeVisual: true }).window;
  for (const k of ["window", "document", "Node", "Element", "HTMLElement", "DocumentFragment", "Text", "Comment", "SVGElement", "MutationObserver", "Event", "MouseEvent"]) globalThis[k] = w[k] ?? w;
  const dlg = w.document.getElementById("obeya-list");
  dlg.showModal = () => dlg.setAttribute("open", "");
  dlg.close = () => { if (dlg.hasAttribute("open")) { dlg.removeAttribute("open"); dlg.dispatchEvent(new w.Event("close")); } };
  const answer = (path) => {
    if (path === "/state") return { ok: true, status: 200, body: { login: "ana", readable: true, chats: [{ cid: "dk4m6de2h", title: "Dark mode for the dashboard", kind: "epic", ticket: 421, at: Date.now() }], pins: [], recent: [] } };
    if (path === "/tickets") return { ok: true, status: 200, body: { tickets: TICKETS, left_out: [] } };
    return { ok: false, status: 404, body: null };
  };
  const side = await import(new URL("../dist/view/side.js", import.meta.url).href);
  side.forgetWorld();
  const ctx = { document: w.document, store: { state: { phase: "ready", needs: [], login: "ana" } }, source: { get: async (p) => answer(p), request: async (_m, p) => answer(p) }, toast() {}, confirm: async () => false };
  const { mountList } = await import(new URL("../dist/view/list.js", import.meta.url).href);
  mountList(ctx);
  const route = () => w.location.pathname.slice(4) + w.location.search + w.location.hash;
  return { w, d: w.document, route };
}

for (const [at, want] of [
  ["/t/431?list=tasks", "/t/431?list=tasks&sort=stage&dir=asc"],
  ["/?list=chats", "/?list=chats&sort=at&dir=asc"],
  ["/?list=recent", "/?list=recent&sort=t&dir=desc"],
  ["/?list=release&release=next", "/?list=release&release=next&sort=stage&dir=asc"],
  ["/?list=tasks&dir=desc", "/?list=tasks&sort=stage&dir=desc"],
  ["/?list=tasks&sort=zzz", "/?list=tasks&sort=stage&dir=asc"],
  ["/?list=tasks&sort=bogus&dir=desc", "/?list=tasks&sort=stage&dir=desc"],
  ["/?list=chats&sort=title", "/?list=chats&sort=title&dir=asc"],
  ["/?list=recent&sort=t", "/?list=recent&sort=t&dir=desc"],
]) {
  test("a list opened at " + at + " names the order it shows, in place", async (t) => {
    if (!windowOr(t)) return;
    const { w, d, route } = await openRoom(at);
    assert.ok(d.getElementById("obeya-list").hasAttribute("open"), "the list is open");
    assert.equal(route(), want);
    assert.equal(w.history.length, 1, "with no step of its own");
  });
}

test("a list whose address names its order keeps it as it is", async (t) => {
  if (!windowOr(t)) return;
  const { route } = await openRoom("/?list=tasks&sort=title&dir=desc&filter=dark");
  assert.equal(route(), "/?list=tasks&sort=title&dir=desc&filter=dark");
});
