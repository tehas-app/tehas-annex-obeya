// The top bar's Milestones button, the Milestones menu and the no-board
// state: what each says of releases that are read, none planned, or that
// cannot be read (OB-109, OB-120, hard rule 4), and the press that opens
// the Milestones view by its address. The window is the oracle's jsdom,
// as in view.test.mjs; where the oracle is not installed the window tests
// stay aside and say so.
import { createRequire } from "node:module";
import test from "node:test";
import assert from "node:assert/strict";

const requireFromOracle = createRequire(new URL("../prototype/oracle/package.json", import.meta.url));
let JSDOM = null;
try {
  JSDOM = requireFromOracle("jsdom").JSDOM;
} catch {
  // The pages step installs the oracle; a bare checkout has no window to borrow.
}
const NO_WINDOW = "the oracle's jsdom is not installed here (npm ci in the oracle folder)";
// Solid's html template reads the global document when it loads, so a
// window is set before the view's modules are; each test opens its own
// page beside it.
const globalsOf = (w) => {
  for (const k of ["window", "document", "Node", "Element", "HTMLElement", "DocumentFragment", "Text", "Comment", "SVGElement", "MutationObserver", "Event", "MouseEvent"]) globalThis[k] = w[k] ?? w;
};
let ms = null;
let rel = null;
if (JSDOM) {
  globalsOf(new JSDOM("<!doctype html><html><body></body></html>").window);
  ms = await import(new URL("../dist/view/milestones.js", import.meta.url).href);
  rel = await import(new URL("../dist/view/releases.js", import.meta.url).href);
}


const t = (issue, stage) => ({ issue, title: "T" + issue, stage });
const BOARD = {
  slots: [
    { slot: "current", title: "0.8 Hiljainen Hirvi", units: [{ pin: { issue: 406 }, title: "", tickets: [t(406, "finished"), t(440, "underway")] }] },
    { slot: "next", title: "0.9 Ripeä Ilves", units: [{ pin: { epic: 412 }, title: "", tickets: [t(409, "finished"), t(427, "underway"), t(428, "open"), t(429, "review")] }] },
    { slot: "backlog", title: "0.10 Kirkas Kettu", units: [] },
  ],
  basis: "b1",
};
const READ = { ok: true, status: 200, body: BOARD };
const NONE = { ok: false, status: 404, body: { error: "This factory plans no releases.", planned: false } };
const UNREAD = { ok: false, status: 502, body: { error: "Obeya cannot reach the factory's records just now. Try again soon." } };

test("the button names the current release, or says why it cannot, never a placeholder", (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const read = ms.buttonSays(rel.releasesOf(READ));
  assert.deepEqual([read.word, read.tag, read.label], ["Current ", "0.8", "Milestones. Current release: 0.8 Hiljainen Hirvi"]);
  assert.equal(read.title, "Current release: 0.8 Hiljainen Hirvi. Working on 0.9 Ripeä Ilves: 1 finished, 2 in progress, 1 in line, 0 waiting on someone");
  const unread = ms.buttonSays(rel.releasesOf(UNREAD));
  assert.deepEqual([unread.tag, unread.title, unread.label], ["Unreadable", "The releases cannot be read now.", "Milestones. The releases cannot be read now."]);
  const none = ms.buttonSays(rel.releasesOf(NONE));
  assert.deepEqual([none.tag, none.title, none.label], ["–", "This factory plans no releases.", "Milestones. This factory plans no releases."]);
  const first = ms.buttonSays({ kind: "unknown" });
  assert.ok(!/not read yet|\d/.test(first.label + first.title + first.tag), "while the first read is out it names no release");
});

/** The page with its top bar, menu region and sheet, mounted on a fake annex. */
async function openPage(releases, at = "/") {
  const dom = new JSDOM(`<!doctype html><html><head><base href="/app/"></head><body><header class="topbar">
<button class="obeya-nav-btn" id="obeya-tasks-btn" type="button" aria-expanded="false"></button>
<button class="obeya-nav-btn" id="obeya-milestones" type="button" aria-expanded="false" aria-controls="obeya-mega"></button></header>
<div class="obeya-scrim" id="obeya-scrim" hidden></div><div class="obeya-mega" id="obeya-mega" role="region" hidden></div>
<dialog class="obeya-sheet" id="obeya-sheet"></dialog></body></html>`, { url: "http://127.0.0.1:9/app" + at, pretendToBeVisual: true });
  const w = dom.window;
  globalsOf(w);
  w.HTMLDialogElement.prototype.showModal = function () { this.setAttribute("open", ""); };
  w.HTMLDialogElement.prototype.close = function () { if (this.hasAttribute("open")) { this.removeAttribute("open"); this.dispatchEvent(new w.Event("close")); } };
  rel.forgetReleases();
  ms.closeMenu({ document: w.document });
  const sent = [];
  const source = {
    async request(method, path) {
      sent.push(method + " " + path);
      if (path === "/releases") return typeof releases === "function" ? releases() : releases;
      if (path === "/tickets") return { ok: true, status: 200, body: { tickets: [{ n: 440, title: "Footer overlaps the chat on phones", stage: "build", says: "Being built" }] } };
      return { ok: false, status: 404, body: null };
    },
    get(path) { return this.request("GET", path); },
  };
  const ctx = { document: w.document, store: { state: { phase: "ready" } }, source, toast() {}, confirm: async () => false };
  ms.mountMilestones(ctx);
  await settle();
  const route = () => w.location.pathname.slice(4) + w.location.search;
  return { w, ctx, d: w.document, sent, route, btn: w.document.getElementById("obeya-milestones"), box: w.document.getElementById("obeya-mega"), sheet: w.document.getElementById("obeya-sheet") };
}
const settle = (ms = 30) => new Promise((r) => setTimeout(r, ms));
const byText = (d, sel, text) => [...d.querySelectorAll(sel)].find((x) => x.textContent.includes(text));

test("the menu shows each release and opens the Milestones view by its address", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const p = await openPage(READ, "/t/431");
  assert.match(p.btn.textContent, /Current 0\.8/);
  assert.ok(!/Live/.test(p.btn.textContent + p.btn.title));
  p.btn.click();
  await settle();
  assert.equal(p.box.hidden, false);
  assert.equal(p.btn.getAttribute("aria-expanded"), "true");
  assert.equal(p.box.querySelectorAll(".obeya-rel-col").length, 3);
  assert.equal(p.box.querySelector(".obeya-rel-col .obeya-col-head b").textContent, "0.8 Hiljainen Hirvi");
  const row = byText(p.d, "#obeya-mega .obeya-mega-row", "#440");
  assert.equal(row.querySelector(".obeya-m").textContent, "Being built", "the ticket's words, as /tickets says them");
  assert.equal(p.route(), "/t/431", "a menu has no address");
  byText(p.d, "#obeya-mega .obeya-btn", "Open the Milestones view").click();
  assert.equal(p.box.hidden, true, "the menu closes first");
  assert.equal(p.route(), "/t/431?view=milestones", "the board follows this address (U1)");
  assert.equal(p.sheet.open, false, "a factory with releases gets no no-board sheet");
});

test("releases that cannot be read: the button and menu say so, and the board shows no release", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const p = await openPage(UNREAD, "/?view=milestones");
  assert.equal(p.btn.getAttribute("aria-label"), "Milestones. The releases cannot be read now.");
  assert.equal(p.btn.querySelector(".obeya-live-tag").textContent, "Unreadable");
  assert.equal(p.btn.title, "The releases cannot be read now.");
  assert.equal(p.sheet.open, true);
  assert.equal(p.sheet.querySelector(".obeya-board-body p.obeya-no-comments").textContent, "The releases cannot be read now.");
  assert.equal(p.sheet.querySelector("#obeya-sheet-title").textContent, "Milestones");
  assert.equal(p.sheet.querySelector(".obeya-sheet-meta").textContent, "");
  assert.equal(p.sheet.querySelector(".obeya-board-col, .obeya-board-card, .obeya-auto, .obeya-sheet-foot"), null);
  assert.ok(!/\d+\.\d+|#\d+|No release/.test(p.sheet.textContent));
  p.sheet.querySelector(".obeya-close").click();
  assert.equal(p.sheet.open, false);
  assert.equal(p.route(), "/", "closing writes the view away");
  p.btn.click();
  await settle();
  assert.equal(byText(p.d, "#obeya-mega p.obeya-col-none", "cannot be read").textContent, "The releases cannot be read now.");
  assert.equal(p.box.querySelectorAll(".obeya-rel-col, .obeya-skel, .obeya-head-skel").length, 0);
});

test("a factory that plans no releases has an empty board and says so, not one that cannot be read", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const p = await openPage(NONE, "/?view=milestones");
  assert.equal(p.sheet.open, true);
  assert.equal(p.sheet.querySelector(".obeya-board-none").textContent, "This factory plans no releases.");
  assert.ok(!/Cannot read the factory|cannot reach/.test(p.sheet.textContent));
  byText(p.d, "#obeya-sheet .obeya-btn", "Done").click();
  assert.equal(p.sheet.open, false);
  assert.equal(p.route(), "/");
  assert.equal(p.btn.title, "This factory plans no releases.");
  p.btn.click();
  await settle();
  assert.equal(byText(p.d, "#obeya-mega .obeya-col-none", "plans no releases").textContent, "This factory plans no releases.");
  p.w.history.pushState(null, "", "/app/?view=milestones");
  p.w.dispatchEvent(new p.w.PopStateEvent("popstate"));
  await settle();
  assert.equal(p.sheet.open, true, "a step to the view's address opens it again");
});

/** The board's columns drawn into the sheet as U1 draws them, and the sheet opened. */
const drawBoard = (p) => {
  const cols = p.d.createElement("div");
  cols.className = "obeya-board-cols";
  for (const slot of ["current", "next", "backlog"]) {
    const col = p.d.createElement("div");
    col.className = "obeya-board-col";
    col.innerHTML = `<div class="obeya-ms-top"><span class="obeya-ms-when">${slot}</span></div>`;
    cols.append(col);
  }
  p.sheet.replaceChildren(cols);
  p.sheet.showModal();
};

test("a read that fails while the board is drawn leaves the board, and one that reads again takes the no-board away", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  let answer = READ;
  const p = await openPage(() => answer, "/?view=milestones");
  drawBoard(p);
  for (const a of [UNREAD, { ok: false, status: 0, body: null }, READ]) {
    answer = a;
    await rel.readReleases(p.ctx);
    await settle();
    assert.equal(p.sheet.querySelectorAll(".obeya-board-col").length, 3, "the board stays after a " + a.status);
    assert.equal(p.sheet.querySelector(".obeya-no-comments"), null);
    assert.equal(p.sheet.open, true);
  }
  p.sheet.replaceChildren();
  answer = UNREAD;
  await rel.readReleases(p.ctx);
  await settle();
  assert.equal(p.sheet.querySelector(".obeya-no-comments").textContent, "The releases cannot be read now.", "an empty sheet gets the no-board");
  answer = READ;
  await rel.readReleases(p.ctx);
  await settle();
  assert.equal(ms.showsNoBoard(p.ctx), false);
  assert.equal(p.sheet.querySelector(".obeya-sheet-head, .obeya-no-comments"), null, "read again, the no-board is taken away");
  assert.equal(p.route(), "/?view=milestones");
});

test("a step away from the view while the no-board shows clears all it drew", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const p = await openPage(NONE, "/?view=milestones");
  assert.equal(p.sheet.open, true);
  assert.ok(p.sheet.querySelector(".obeya-board-none"));
  p.w.history.pushState(null, "", "/app/t/5");
  p.w.dispatchEvent(new p.w.PopStateEvent("popstate"));
  await settle();
  assert.equal(p.sheet.open, false);
  assert.equal(p.sheet.children.length, 0, "no head, body or Done left in the sheet");
  assert.equal(p.sheet.classList.contains("obeya-wide"), false);
  assert.equal(p.route(), "/t/5");
});

test("a board drawn again in two steps is not drawn over, and keeps its width", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  let answer = UNREAD;
  const p = await openPage(() => answer, "/?view=milestones");
  drawBoard(p);
  p.sheet.classList.add("obeya-wide");
  await settle();
  // Emptied, then filled after a microtask.
  const cols = p.sheet.firstElementChild;
  p.sheet.replaceChildren();
  await Promise.resolve();
  p.sheet.append(cols);
  await settle();
  assert.equal(ms.showsNoBoard(p.ctx), false, "the no-board is not drawn beside the board");
  assert.deepEqual([...p.sheet.children].map((c) => c.className), ["obeya-board-cols"]);
  answer = READ;
  await rel.readReleases(p.ctx);
  await settle();
  assert.equal(p.sheet.classList.contains("obeya-wide"), true);
});

test("the no-board taken away while the board is not drawn yet: shutting the empty sheet leaves the view", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  let answer = UNREAD;
  const p = await openPage(() => answer, "/?view=milestones");
  assert.equal(ms.showsNoBoard(p.ctx), true);
  answer = READ;
  await rel.readReleases(p.ctx);
  await settle();
  assert.equal(p.sheet.children.length, 0);
  assert.equal(p.sheet.open, true, "the sheet waits open for the board");
  p.sheet.close();
  await settle();
  assert.equal(p.route(), "/", "the address no longer says the view");
});

// The tour's hook (U8 finds it by name, never by an import of its own):
// one call shows the Milestones board, or hides what it showed, and the
// address is never written.
const hookOf = async () => (await import(new URL("../dist/view/milestones.js", import.meta.url).href))["showBoard"];

test("the tour's hook shows the Milestones board on one call without writing the address, and hides what it showed", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const showBoard = await hookOf();
  assert.equal(typeof showBoard, "function", "found by its name");
  assert.equal(showBoard.length, 1, "showBoard(on: boolean)");
  const p = await openPage(READ, "/");
  const hist = p.w.history.length;
  showBoard(true);
  await settle();
  assert.equal(p.sheet.open, true);
  assert.ok(p.sheet.querySelector(".obeya-board-cols"), "the board's columns are there");
  assert.deepEqual([...p.sheet.querySelectorAll(".obeya-board-col .obeya-ms-when")].map((x) => x.textContent), ["current", "next", "backlog"]);
  assert.equal(p.sheet.querySelector("#obeya-sheet-title").textContent, "Milestones");
  assert.ok(byText(p.d, "#obeya-sheet .obeya-board-card", "#440"), "with the tickets of each release");
  assert.deepEqual([p.route(), p.w.history.length], ["/", hist], "the address is left alone");
  showBoard(true);
  await settle();
  assert.equal(p.sheet.querySelectorAll(".obeya-board-cols").length, 1, "a second call draws nothing twice");
  await rel.readReleases(p.ctx);
  await settle();
  assert.equal(p.sheet.open, true, "an answer while it shows keeps it");
  assert.equal(p.sheet.querySelectorAll(".obeya-board-col").length, 3);
  showBoard(false);
  await settle();
  assert.equal(p.sheet.open, false, "one call hides it");
  assert.equal(p.sheet.children.length, 0, "and takes away all it drew");
  assert.deepEqual([p.route(), p.w.history.length], ["/", hist]);
});

test("the law of the tour's hook: found by its name with its shape, and one call when present does what the step shows", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const mod = await import(new URL("../dist/view/milestones.js", import.meta.url).href);
  assert.ok(Object.hasOwn(mod, "showBoard"), "a named export, so the tour looks it up by name and never imports it");
  assert.equal(typeof mod.showBoard, "function");
  assert.equal(mod.showBoard.length, 1, "showBoard(on: boolean): void");
  const p = await openPage(READ, "/");
  assert.equal(mod.showBoard(true), undefined, "it answers nothing");
  await settle();
  // What the tour's Milestones steps point at, after the one call.
  assert.equal(p.sheet.open, true);
  assert.ok(p.sheet.querySelector(".obeya-board-cols"));
  assert.ok(p.sheet.querySelector(".obeya-board-col:nth-child(2) .obeya-board-list"));
  assert.ok(p.sheet.querySelector(".obeya-board-col:nth-child(3)"));
  const auto = p.sheet.querySelector(".obeya-sheet-head .obeya-btn.obeya-auto");
  assert.ok(auto, "the Auto release press is there to be pointed at");
  assert.equal(auto.textContent, "Auto release");
  assert.equal(auto.disabled, true, "the board the tour shows is only to look at");
  assert.equal(p.route(), "/");
  assert.equal(mod.showBoard(false), undefined);
  await settle();
  assert.equal(p.sheet.open, false, "one call hides it");
  assert.equal(p.route(), "/");
});

test("the tour's hook shows releases that cannot be read as the board does, and a shut sheet leaves the address alone", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const showBoard = await hookOf();
  const p = await openPage(UNREAD, "/");
  showBoard(true);
  await settle();
  assert.equal(p.sheet.open, true);
  assert.equal(p.sheet.querySelector(".obeya-board-body p.obeya-no-comments").textContent, "The releases cannot be read now.");
  await rel.readReleases(p.ctx);
  await settle();
  assert.equal(p.sheet.open, true, "an answer while it shows keeps it");
  p.sheet.close();
  await settle();
  assert.equal(p.sheet.children.length, 0);
  assert.equal(p.route(), "/");
  showBoard(false);
  assert.equal(p.route(), "/");
});

test("the tour's hook hides only what it showed: the Milestones view the address opened stays", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const showBoard = await hookOf();
  const p = await openPage(UNREAD, "/?view=milestones");
  assert.equal(ms.showsNoBoard(p.ctx), true);
  showBoard(true);
  showBoard(false);
  await settle();
  assert.equal(p.sheet.open, true);
  assert.equal(ms.showsNoBoard(p.ctx), true);
  assert.equal(p.route(), "/?view=milestones");
});

test("the board the tour shows gets no release press, so nothing on it can prepare or release", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const showBoard = await hookOf();
  const p = await openPage(READ, "/");
  // The presses are mounted as the page mounts them, beside Milestones.
  rel.mountReleases(p.ctx);
  await settle();
  showBoard(true);
  await settle(300);
  assert.equal(p.sheet.querySelectorAll(".obeya-board-col").length, 3, "the tour's columns are drawn");
  assert.equal(p.sheet.querySelectorAll(".obeya-rel-press, .obeya-ms-release").length, 0, "no press is drawn into a board only to look at");
  await rel.readReleases(p.ctx);
  await settle(200);
  assert.equal(p.sheet.querySelectorAll(".obeya-rel-press").length, 0, "nor after an answer draws it again");
  assert.ok(!p.sent.some((s) => s.startsWith("POST")), "nothing is sent but reads");
  showBoard(false);
  await settle();
  assert.equal(p.sheet.open, false);
});

test("the board the tour shows gives way when another drawing comes into the sheet", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const showBoard = await hookOf();
  const p = await openPage(READ, "/");
  showBoard(true);
  await settle();
  const other = p.d.createElement("div");
  other.className = "u4-ticket";
  p.sheet.append(other);
  await rel.readReleases(p.ctx);
  await settle();
  assert.deepEqual([...p.sheet.children].map((c) => c.className), ["u4-ticket"], "only the other drawing is left");
  assert.equal(ms.showsNoBoard(p.ctx), false);
  showBoard(false);
  await settle();
  assert.deepEqual([...p.sheet.children].map((c) => c.className), ["u4-ticket"]);
  assert.equal(p.sheet.open, true, "the sheet stays open with the other drawing");
});

test("the board the tour shows takes the width it set when it gives way, and leaves a closed sheet narrow", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const showBoard = await hookOf();
  const p = await openPage(READ, "/");
  rel.mountReleases(p.ctx);
  await settle();
  showBoard(true);
  await settle();
  assert.equal(p.sheet.classList.contains("obeya-wide"), true);
  const other = p.d.createElement("div");
  other.className = "u4-ticket";
  p.sheet.append(other);
  await rel.readReleases(p.ctx);
  await settle();
  assert.equal(p.sheet.classList.contains("obeya-wide"), false, "the other drawing gets no width it did not ask for");
  other.remove();
  await settle(50);
  showBoard(false);
  await settle();
  assert.equal(p.sheet.open, false);
  assert.equal(p.sheet.classList.contains("obeya-wide"), false, "the closed, empty sheet is not left wide");
});

test("showing the tour's board asks the presses for no read", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const showBoard = await hookOf();
  const p = await openPage(READ, "/");
  rel.mountReleases(p.ctx);
  await settle(200);
  const before = p.sent.filter((s) => s === "GET /releases").length;
  showBoard(true);
  await settle(300);
  assert.ok(p.sheet.querySelector(".obeya-board-col"), "the tour's board is drawn");
  assert.equal(p.sent.filter((s) => s === "GET /releases").length, before, "the board only to look at starts no read");
});
