// The board (U1) and the Milestones part (U2) mounted together, as the
// page mounts them: the board draws its head and an empty body when there
// is no board to draw, and the Milestones part says why in that body (a
// factory that plans no releases, with its Done; releases that cannot be
// read, with no foot). The window is the oracle's jsdom; where the oracle
// has not been installed these tests say so and stay aside, and under CI
// they fail.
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

const KEYS = ["window", "document", "Node", "Element", "HTMLElement", "DocumentFragment", "Text", "Comment", "SVGElement", "MutationObserver", "Event", "MouseEvent"];
const globalsOf = (w) => {
  for (const k of KEYS) globalThis[k] = w[k] ?? w;
};
let board = null;
let ms = null;
let rel = null;
if (JSDOM) {
  globalsOf(new JSDOM("<!doctype html><html><body></body></html>").window);
  board = await import(new URL("../dist/view/board.js", import.meta.url).href);
  ms = await import(new URL("../dist/view/milestones.js", import.meta.url).href);
  rel = await import(new URL("../dist/view/releases.js", import.meta.url).href);
}

const PAGE = `<!doctype html><html><head><base href="/app/"></head><body><header class="topbar">
<button class="obeya-nav-btn" id="obeya-tasks-btn" type="button" aria-expanded="false"></button>
<button class="obeya-nav-btn" id="obeya-milestones" type="button" aria-expanded="false" aria-controls="obeya-mega"></button></header>
<div class="obeya-toast" id="obeya-toast" hidden></div>
<div class="obeya-scrim" id="obeya-scrim" hidden></div><div class="obeya-mega" id="obeya-mega" role="region" hidden></div>
<dialog class="obeya-sheet" id="obeya-sheet" aria-labelledby="obeya-sheet-title"></dialog></body></html>`;

const NONE = { ok: false, status: 404, body: { error: "This factory plans no releases.", planned: false } };
const UNREAD = { ok: false, status: 502, body: { error: "Obeya cannot reach the factory's records just now. Try again soon." } };
const unit = (pin, title, tickets) => ({ pin, title, fixed: true, frozen: false, urgent: false, pinned: false, tickets });
const tk = (issue, title, stage) => ({ issue, title, stage, urgent: false, chosen: false });
const READ = {
  ok: true,
  status: 200,
  body: {
    basis: "b1",
    slots: [
      { slot: "current", title: "0.8 Hiljainen Hirvi", units: [unit({ issue: 440 }, "Footer", [tk(440, "Footer", "underway")])] },
      { slot: "next", title: "0.9 Ripeä Ilves", units: [unit({ issue: 455 }, "Undo", [tk(455, "Undo", "open")])] },
      { slot: "backlog", title: "0.10 Kirkas Kettu", units: [unit({ issue: 457 }, "Faster first load of the console", [tk(457, "Faster first load of the console", "underway")])] },
    ],
  },
};
// /tickets as the annex gives them, for the board's own read.
const TICKETS = {
  ok: true,
  status: 200,
  body: {
    tickets: [
      { n: 440, title: "Footer", stage: "build", kind: "running", frozen: true },
      { n: 455, title: "Undo", stage: "queue", kind: "queued", frozen: false },
    ],
  },
};

const settle = (ms = 30) => new Promise((r) => setTimeout(r, ms));
async function until(fn, ms = 3000) {
  const end = Date.now() + ms;
  for (;;) {
    const v = fn();
    if (v || Date.now() > end) return v;
    await settle(10);
  }
}

/** The page with the board and the Milestones part mounted, in the page's order, on a fake annex. */
async function openPage(releases, at) {
  const w = new JSDOM(PAGE, { url: "http://127.0.0.1:9/app" + at, pretendToBeVisual: true }).window;
  globalsOf(w);
  w.HTMLDialogElement.prototype.showModal = function () { this.setAttribute("open", ""); };
  w.HTMLDialogElement.prototype.close = function () { if (this.hasAttribute("open")) { this.removeAttribute("open"); this.dispatchEvent(new w.Event("close")); } };
  w.matchMedia = () => ({ matches: false, addEventListener() {} });
  w.Element.prototype.scrollIntoView = function () {};
  rel.forgetReleases();
  ms.closeMenu({ document: w.document });
  const answer = (path) => (path === "/releases" ? structuredClone(releases) : path === "/tickets" ? structuredClone(TICKETS) : { ok: false, status: 404, body: null });
  const source = { request: async (_m, p) => answer(p), get: async (p) => answer(p) };
  const ctx = { document: w.document, store: { state: { phase: "ready" } }, source, toast() {}, confirm: async () => false };
  board.mountBoard(ctx);
  ms.mountMilestones(ctx);
  const route = () => w.location.pathname.slice(4) + w.location.search;
  return { w, d: w.document, route, sheet: w.document.getElementById("obeya-sheet"), btn: w.document.getElementById("obeya-milestones") };
}

test("with the board mounted, a factory that plans no releases gets the sentence and a Done", async (t) => {
  if (!windowOr(t)) return;
  const p = await openPage(NONE, "/?view=milestones");
  const none = await until(() => p.sheet.querySelector(".obeya-board-body .obeya-board-none"));
  assert.ok(none, "the board's body says why there is no board");
  assert.equal(none.textContent, "This factory plans no releases.");
  assert.ok(!/Cannot read the factory|cannot reach/.test(p.sheet.textContent));
  assert.equal(p.sheet.querySelectorAll(".obeya-sheet-head").length, 1, "one head, the board's");
  assert.equal(p.sheet.querySelector(".obeya-board-col, .obeya-auto"), null, "nothing to drag and nothing to plan");
  const done = [...p.sheet.querySelectorAll(".obeya-btn")].find((b) => b.textContent === "Done");
  assert.ok(done, "a Done to leave by");
  done.click();
  await until(() => !p.sheet.open);
  assert.equal(p.sheet.open, false);
  assert.equal(p.route(), "/");
  await settle();
  assert.equal(p.sheet.children.length, 0, "what each part drew is gone with the board");
});

test("with the board mounted, releases that cannot be read are said in the board's body, with no foot", async (t) => {
  if (!windowOr(t)) return;
  const p = await openPage(UNREAD, "/?view=milestones");
  const said = await until(() => p.sheet.querySelector(".obeya-board-body p.obeya-no-comments"));
  assert.ok(said, "the board's body says the releases cannot be read");
  assert.equal(said.textContent, "The releases cannot be read now.");
  assert.equal(p.sheet.querySelector("#obeya-sheet-title").textContent, "Milestones");
  assert.equal(p.sheet.querySelector(".obeya-sheet-meta").textContent, "");
  assert.equal(p.sheet.querySelector(".obeya-board-col, .obeya-board-card, .obeya-auto, .obeya-sheet-foot"), null);
  p.sheet.querySelector(".obeya-close").click();
  await until(() => !p.sheet.open);
  assert.equal(p.route(), "/");
  await settle();
  assert.equal(p.sheet.children.length, 0, "the sentence goes with the board");
});

test("a board read again after none draws the sentence again, once", async (t) => {
  if (!windowOr(t)) return;
  const p = await openPage(NONE, "/?view=milestones");
  await until(() => p.sheet.querySelector(".obeya-board-none"));
  // The board read again (a move's own read, a second opening) draws its head and body again.
  p.w.history.pushState(null, "", "/app/");
  p.w.dispatchEvent(new p.w.PopStateEvent("popstate"));
  await until(() => !p.sheet.open);
  p.w.history.pushState(null, "", "/app/?view=milestones");
  p.w.dispatchEvent(new p.w.PopStateEvent("popstate"));
  await until(() => p.sheet.querySelector(".obeya-board-none"));
  await settle();
  assert.equal(p.sheet.querySelectorAll(".obeya-board-none").length, 1);
  assert.equal(p.sheet.querySelectorAll(".obeya-sheet-foot").length, 1);
});
