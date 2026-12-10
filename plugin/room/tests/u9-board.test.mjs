// The address across views, as the board leaves it: a card's title pushes
// the ticket's chat and only then shuts the sheet, so a part that hears
// the sheet shut (the Milestones view clears its own drawing then, and
// takes the view out of the address when it still names it) reads the
// ticket's address and leaves the board's step in history for back. The
// window is the oracle's jsdom; where the oracle has not been installed
// these tests say so and stay aside, and under CI they fail.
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
<div class="obeya-toast" id="obeya-toast" hidden></div>
<dialog class="obeya-sheet" id="obeya-sheet" aria-labelledby="obeya-sheet-title"></dialog></body></html>`;

const unit = (pin, title, tickets) => ({ pin, title, fixed: true, frozen: false, urgent: false, pinned: false, tickets });
const tk = (issue, title) => ({ issue, title, stage: "open", urgent: false, chosen: false });
const RELEASES = {
  basis: "b1",
  slots: [
    { slot: "current", title: "0.8 Hiljainen Hirvi", units: [unit({ issue: 455 }, "Export the report", [tk(455, "Export the report")])] },
    { slot: "next", title: "0.9 Ripeä Ilves", units: [unit({ issue: 456 }, "Faster first load", [tk(456, "Faster first load")])] },
    { slot: "backlog", title: null, units: [] },
  ],
};

test("a card's title pushes its ticket's chat before the sheet shuts, so back lands on the board", async (t) => {
  if (!windowOr(t)) return;
  const w = new JSDOM(PAGE, { url: "http://127.0.0.1:9/app/", pretendToBeVisual: true }).window;
  w.HTMLDialogElement.prototype.showModal = function () { this.open = true; };
  // As jsdom does: the close event is heard at once, inside close().
  w.HTMLDialogElement.prototype.close = function () { this.open = false; this.dispatchEvent(new w.Event("close")); };
  w.matchMedia = () => ({ matches: false, addEventListener() {} });
  w.Element.prototype.scrollIntoView = function () {};
  w.Element.prototype.animate = function () { return { cancel() {} }; };
  for (const k of ["window", "document", "Node", "Element", "HTMLElement", "DocumentFragment", "Text", "Comment", "SVGElement", "MutationObserver", "Event", "MouseEvent"]) globalThis[k] = w[k] ?? w;
  const answer = (path) => {
    if (path === "/releases") return { ok: true, status: 200, body: structuredClone(RELEASES) };
    if (path === "/tickets") return { ok: true, status: 200, body: { tickets: [] } };
    return { ok: false, status: 404, body: null };
  };
  const source = { request: async (_m, p) => answer(p), get: async (p) => answer(p) };
  const ctx = { document: w.document, store: { state: { phase: "ready" } }, source, toast() {}, confirm: async () => true };
  const board = await import(new URL("../dist/view/board.js", import.meta.url).href);
  board.mountBoard(ctx);
  const route = () => w.location.pathname.slice(4) + w.location.search + w.location.hash;
  const sheet = w.document.getElementById("obeya-sheet");
  const heard = [];
  // A part that follows the sheet, as the Milestones view does.
  sheet.addEventListener("close", () => {
    heard.push(route());
    if (/view=milestones/.test(route())) w.history.replaceState(null, "", "/app/");
  });
  board.openBoard(ctx);
  const end = Date.now() + 3000;
  while (!sheet.querySelector('.obeya-board-card[data-obeya-n="455"] .obeya-bc-title') && Date.now() < end) await new Promise((r) => setTimeout(r, 10));
  assert.equal(route(), "/?view=milestones");
  sheet.querySelector('.obeya-board-card[data-obeya-n="455"] .obeya-bc-title').click();
  assert.deepEqual(heard, ["/t/455"], "the sheet shuts once the ticket's chat is the address");
  assert.equal(route(), "/t/455");
  assert.ok(!sheet.open, "and the board has left the sheet");
  w.history.back();
  const back = Date.now() + 3000;
  while (route() !== "/?view=milestones" && Date.now() < back) await new Promise((r) => setTimeout(r, 10));
  assert.equal(route(), "/?view=milestones", "back lands on the board's step");
});
