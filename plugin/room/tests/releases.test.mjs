// The release presses (D10), their roll (D13) and the Approve dialog: the
// model read from the board's answer, and the presses drawn into the
// board's column heads under a browser's own window, asked first and sent
// as industry takes them. The window is the oracle's jsdom, as in
// view.test.mjs; where the oracle is not installed the window tests stay
// aside and say so.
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
let rel = null;
if (JSDOM) {
  globalsOf(new JSDOM("<!doctype html><html><body></body></html>").window);
  rel = await import(new URL("../dist/view/releases.js", import.meta.url).href);
}

const OFF = { mode: "off", state: "off", at: null, why: "A person prepares each release: rolling forward is off.", auto: false };
/** The fixture's default offers: the patch can be prepared, the minor waits for next. */
const offers = (patch = {}, minor = {}) => ({
  minor: { version: "0.9.0", state: "none", prepare: { can: false, why: "7 tickets in 0.9 are still open." }, release: { can: false, why: "Prepare the release first." }, pull: null, changes: [], notes: null, uat: null, roll: OFF, ...minor },
  patch: { version: "0.8.1", state: "none", prepare: { can: true, why: null }, release: { can: false, why: "Prepare the release first." }, pull: null, changes: [], notes: null, uat: null, roll: OFF, ...patch },
});
const PREPARED = {
  state: "prepared", prepare: { can: false, why: "A version bump waits to be released." }, release: { can: true, why: null },
  pull: { number: 480, url: "https://example.com/acme/acme-web/pull/480" },
  changes: [{ issue: 406, title: "Copy keeps the line breaks", kind: "bug" }, { issue: 407, title: "Newer browser for the checks", kind: "chore" }],
  notes: "Fixes merged since **0.8.0**.", uat: { url: "https://uat-480.acme.tehas/", state: "serving" },
};
const board = (release) => ({ slots: [{ slot: "current", title: "0.8 Hiljainen Hirvi", units: [] }, { slot: "next", title: "0.9 Ripeä Ilves", units: [] }, { slot: "backlog", title: "0.10 Kirkas Kettu", units: [] }], basis: "b1", release });

test("a press reads industry's offer: Prepare off with why, Prepare on, then Approve", (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const now = Date.parse("2026-12-09T12:00:00Z");
  const minor = rel.pressOf(offers(), "minor", false, now);
  assert.equal(minor.label, "Prepare release 0.9");
  assert.equal(minor.on, false);
  assert.equal(minor.why, "7 tickets in 0.9 are still open.");
  assert.equal(minor.roll, null, "a factory that does not roll says nothing of it");
  const patch = rel.pressOf(offers(), "patch", false, now);
  assert.deepEqual([patch.label, patch.on, patch.why], ["Prepare patch 0.8.1", true, null]);
  assert.equal(rel.pressOf(offers(), "patch", true, now).on, false, "a busy press is off");
  const approve = rel.pressOf(offers(PREPARED), "patch", false, now);
  assert.equal(approve.label, "Approve patch 0.8.1");
  assert.equal(approve.on, true);
  assert.deepEqual(approve.approve.groups.map((g) => g.label), ["Bugs", "Chores"]);
  assert.equal(approve.approve.uat, "https://uat-480.acme.tehas/");
  assert.equal(approve.approve.pull.url, "https://example.com/acme/acme-web/pull/480");
});

test("an answer without the presses, or with one that does not read, leaves them off and says so", (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  for (const r of [undefined, null, {}, { minor: { state: "prepared" }, patch: { version: 1 } }]) {
    for (const kind of ["minor", "patch"]) {
      const p = rel.pressOf(r, kind, false, 0);
      assert.equal(p.on, false);
      assert.equal(p.why, "The release presses cannot be read now.");
      assert.equal(p.label, kind === "minor" ? "Prepare release" : "Prepare patch");
    }
  }
});

test("the roll says why it waits, that it is done, or that it was prepared on its own, once", (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const now = Date.parse("2026-12-09T12:12:00Z");
  const waiting = offers({ roll: { mode: "prepare", state: "waiting", at: null, why: "1 ticket in 0.8 is still open.", auto: false } },
    { roll: { mode: "prepare", state: "waiting", at: null, why: "7 tickets in 0.9 are still open.", auto: false } });
  assert.equal(rel.pressOf(waiting, "patch", false, now).roll, "Rolls on its own once it is done: 1 ticket in 0.8 is still open.");
  assert.equal(rel.pressOf(waiting, "minor", false, now).roll, "Rolls on its own once it is done.", "the why the press says is not said twice");
  const due = offers({ roll: { mode: "prepare", state: "due", at: null, why: null, auto: false } });
  assert.equal(rel.pressOf(due, "patch", false, now).roll, "Done. The version bump is prepared on the next pass.");
  const rolled = offers({ ...PREPARED, roll: { mode: "prepare", state: "prepared", at: "2026-12-09T12:00:00Z", why: null, auto: true } });
  const p = rel.pressOf(rolled, "patch", false, now);
  assert.equal(p.roll, "Prepared on its own 12 min ago. Approve it to release.");
  assert.equal(p.approve.auto, "The version bump was prepared on its own 12 min ago, once the release was done.");
  assert.equal(rel.pressOf(offers({ roll: { mode: "prepare", state: "waiting", at: null, why: null, auto: false } }), "patch", false, now).roll, null, "a roll that does not read is left out");
});

test("the board's answer: read, none planned in industry's words, or unreadable", (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  assert.equal(rel.releasesOf({ ok: true, status: 200, body: board(offers()) }).kind, "read");
  assert.deepEqual(rel.releasesOf({ ok: false, status: 404, body: { error: "This factory plans no releases.", planned: false } }), { kind: "none", said: "This factory plans no releases." });
  for (const a of [{ ok: false, status: 502, body: { error: "Obeya cannot reach the factory's records just now. Try again soon." } }, { ok: false, status: 0, body: null }, { ok: true, status: 200, body: { slots: "x" } }, { ok: false, status: 404, body: { error: "Not found." } }]) {
    assert.deepEqual(rel.releasesOf(a), { kind: "unread", said: "The releases cannot be read now." });
  }
});

/** A page with the board's three columns drawn as U1 draws them, head first. */
async function openPage(answers) {
  const dom = new JSDOM(`<!doctype html><html><head><base href="/app/"></head><body>
<dialog class="obeya-sheet" id="obeya-sheet"></dialog><dialog id="obeya-release"></dialog><dialog id="obeya-confirm"></dialog></body></html>`,
  { url: "http://127.0.0.1:9/app/?view=milestones", pretendToBeVisual: true });
  const w = dom.window;
  globalsOf(w);
  // jsdom has no modal dialogs of its own: open and close as a browser's do.
  w.HTMLDialogElement.prototype.showModal = function () { this.setAttribute("open", ""); };
  w.HTMLDialogElement.prototype.close = function () { if (this.hasAttribute("open")) { this.removeAttribute("open"); this.dispatchEvent(new w.Event("close")); } };
  rel.forgetReleases();
  const sent = [], toasts = [];
  const source = {
    async request(method, path, body) {
      sent.push([method, path, body]);
      const a = answers[method + " " + path];
      return typeof a === "function" ? a() : a ?? { ok: false, status: 404, body: null };
    },
    get(path) { return this.request("GET", path); },
  };
  const ctx = { document: w.document, store: { state: { phase: "ready" } }, source, toast: (t) => toasts.push(t), confirm: async () => false };
  rel.mountReleases(ctx);
  await settle();
  const sheet = w.document.getElementById("obeya-sheet");
  // `cards` names the tickets of each column: { current: [406], ... }.
  const drawBoard = (cards = {}) => {
    sheet.replaceChildren();
    const cols = w.document.createElement("div");
    cols.className = "obeya-board-cols";
    for (const slot of ["current", "next", "backlog"]) {
      const col = w.document.createElement("div");
      col.className = "obeya-board-col";
      col.innerHTML = `<div class="obeya-ms-top"><span class="obeya-ms-when">${slot}</span></div><ol class="obeya-board-list">${(cards[slot] ?? []).map((n) => `<li class="obeya-board-card" data-obeya-n="${n}">#${n}</li>`).join("")}</ol>`;
      cols.append(col);
    }
    sheet.append(cols);
  };
  const col = (slot) => [...sheet.querySelectorAll(".obeya-board-col")].find((c) => c.querySelector(".obeya-ms-when").textContent === slot);
  const press = (slot) => col(slot)?.querySelector(".obeya-rel-press");
  return { w, ctx, d: w.document, sent, toasts, drawBoard, col, press, sheet };
}
const settle = (ms = 20) => new Promise((r) => setTimeout(r, ms));
const byText = (d, sel, text) => [...d.querySelectorAll(sel)].find((x) => x.textContent.includes(text));

test("the presses are drawn into the head of next and current, never the backlog, on each drawing of the board", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const p = await openPage({ "GET /releases": { ok: true, status: 200, body: board(offers()) } });
  p.drawBoard();
  await settle();
  const next = p.press("next"), cur = p.press("current");
  assert.ok(next && cur, "both presses are there");
  assert.equal(next.closest(".obeya-ms-top"), p.col("next").firstElementChild, "in the column's head (board.ts columnHead)");
  assert.deepEqual([next.textContent, next.disabled, next.title], ["Prepare release 0.9", true, "7 tickets in 0.9 are still open."]);
  assert.equal(p.col("next").querySelectorAll(".obeya-ms-release-why").length, 1);
  assert.deepEqual([cur.textContent, cur.disabled, cur.title], ["Prepare patch 0.8.1", false, ""]);
  assert.equal(p.col("backlog").querySelector(".obeya-rel-press"), null);
  p.drawBoard();
  await settle();
  assert.equal(p.sheet.querySelectorAll(".obeya-rel-press").length, 2, "a new drawing gets its presses again, one each");
});

test("Prepare asks first, Not yet sends nothing, then it is busy until industry answers", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  let release = offers(), answer;
  const p = await openPage({
    "GET /releases": () => ({ ok: true, status: 200, body: board(release) }),
    "POST /releases/prepare": () => new Promise((r) => (answer = r)),
  });
  p.drawBoard();
  await settle();
  const dlg = p.d.getElementById("obeya-confirm");
  p.press("current").click();
  assert.equal(dlg.open, true);
  assert.equal(dlg.querySelector("h2").textContent, "Prepare patch 0.8.1?");
  assert.ok(dlg.textContent.includes("This opens a version bump for 0.8.1. Nothing is released until you approve it."));
  byText(p.d, "#obeya-confirm .obeya-btn", "Not yet").click();
  assert.equal(dlg.open, false);
  assert.ok(!p.sent.some(([m]) => m === "POST"), "Not yet sends nothing");
  p.press("current").click();
  byText(p.d, "#obeya-confirm .obeya-btn", "Prepare patch 0.8.1").click();
  await settle();
  assert.deepEqual(p.sent.find(([m]) => m === "POST"), ["POST", "/releases/prepare", JSON.stringify({ kind: "patch" })]);
  assert.equal(byText(p.d, "#obeya-confirm .obeya-btn", "Preparing").getAttribute("aria-busy"), "true");
  assert.equal(p.press("current").getAttribute("aria-busy"), "true");
  assert.equal(p.press("current").disabled, true, "not pressed twice");
  const cancel = new p.w.Event("cancel", { cancelable: true });
  assert.equal(dlg.dispatchEvent(cancel), false, "Escape does not take the question away while it runs");
  release = offers(PREPARED, { prepare: { can: false, why: "A version bump waits to be released." } });
  answer({ ok: true, status: 200, body: { ok: true, said: "The release of 0.8.1 is prepared." } });
  await settle();
  assert.deepEqual(p.toasts, ["The release of 0.8.1 is prepared."]);
  assert.equal(dlg.open, false);
  assert.equal(p.press("current").textContent, "Approve patch 0.8.1");
  assert.equal(p.press("next").title, "A version bump waits to be released.");
});

test("Approve shows the bump, the changelog grouped and UAT, asks first, and a refusal shows as industry said it", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const p = await openPage({
    "GET /releases": { ok: true, status: 200, body: board(offers(PREPARED)) },
    "POST /releases/release": { ok: false, status: 409, body: { error: "0.8 gained a ticket since the bump was prepared. The bump is closed.", stale: true } },
  });
  p.drawBoard();
  await settle();
  p.press("current").click();
  const dlg = p.d.getElementById("obeya-release");
  assert.equal(dlg.open, true);
  assert.equal(dlg.querySelector("h2").textContent, "Approve patch 0.8.1");
  const pull = dlg.querySelector("a.obeya-rel-pull");
  assert.ok(dlg.querySelector(".obeya-confirm-what").textContent.startsWith("Version 0.8.1"));
  assert.deepEqual([pull.textContent, pull.target], ["Open the version bump #480", "_blank"]);
  assert.deepEqual([...dlg.querySelectorAll(".obeya-rel-log h4")].map((h) => h.textContent), ["Bugs", "Chores"]);
  assert.equal(dlg.querySelector(".obeya-rel-log ul").textContent, "#406 Copy keeps the line breaks");
  assert.equal(dlg.querySelector(".obeya-rel-notes strong").textContent, "0.8.0");
  assert.equal(byText(p.d, "#obeya-release a.obeya-btn", "Open in a full window").href, "https://uat-480.acme.tehas/");
  assert.ok(byText(p.d, "#obeya-release .obeya-btn", "Open UAT"));
  const go = byText(p.d, "#obeya-release .obeya-confirm-foot .obeya-btn", "Approve");
  go.click();
  const ask = p.d.getElementById("obeya-confirm");
  assert.equal(ask.querySelector("h2").textContent, "Release 0.8.1?");
  assert.ok(ask.textContent.includes("This merges the version bump as you. The release is tagged."));
  byText(p.d, "#obeya-confirm .obeya-btn", "Release 0.8.1").click();
  assert.equal(go.disabled, true, "Approve under the question is off while it runs");
  assert.equal(go.textContent, "Releasing…");
  await settle();
  assert.deepEqual(p.toasts, ["0.8 gained a ticket since the bump was prepared. The bump is closed."]);
  assert.equal(dlg.open, true, "a refusal keeps the dialog");
  assert.deepEqual([go.disabled, go.textContent], [false, "Approve"]);
});

test("a changelog line leaves the board for its ticket's chat, the board kept in history", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const p = await openPage({ "GET /releases": { ok: true, status: 200, body: board(offers(PREPARED)) } });
  p.drawBoard();
  p.sheet.showModal();
  await settle();
  p.press("current").click();
  byText(p.d, "#obeya-release .obeya-rel-line", "#406").click();
  assert.equal(p.d.getElementById("obeya-release").open, false);
  assert.equal(p.sheet.open, false);
  assert.equal(p.w.location.pathname + p.w.location.search, "/app/t/406");
  assert.equal(p.w.history.length, 2, "pushed: back brings the board");
});

/** A GET /releases that answers at once until `hold` is set, then waits for `free`. */
function heldReads(body) {
  const r = { hold: false, frees: [], body, reads: 0 };
  r.answer = () => {
    r.reads++;
    const a = () => (typeof r.fail === "object" ? r.fail : { ok: true, status: 200, body: board(r.body) });
    if (!r.hold) return a();
    return new Promise((res) => r.frees.push(() => res(a())));
  };
  r.free = () => r.frees.splice(0).forEach((f) => f());
  return r;
}

test("after Approve is answered the press stays busy until the releases are read again", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const r = heldReads(offers(PREPARED));
  const p = await openPage({
    "GET /releases": r.answer,
    "POST /releases/release": { ok: true, status: 200, body: { ok: true, said: "0.8.1 is released." } },
  });
  p.drawBoard();
  await settle();
  p.press("current").click();
  byText(p.d, "#obeya-release .obeya-confirm-foot .obeya-btn", "Approve").click();
  r.hold = true;
  byText(p.d, "#obeya-confirm .obeya-btn", "Release 0.8.1").click();
  await settle();
  assert.deepEqual(p.toasts, ["0.8.1 is released."]);
  assert.equal(p.press("current").disabled, true, "the old offer does not come back on while the read is out");
  assert.equal(p.press("current").getAttribute("aria-busy"), "true");
  r.body = offers();
  r.hold = false;
  r.free();
  await settle();
  assert.equal(p.press("current").textContent, "Prepare patch 0.8.1");
  assert.equal(p.press("current").getAttribute("aria-busy"), null);
  assert.equal(p.sent.filter(([m]) => m === "POST").length, 1);
});

test("after Prepare is answered the press stays busy until the read again answers, even one that fails", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const r = heldReads(offers());
  const p = await openPage({
    "GET /releases": r.answer,
    "POST /releases/prepare": { ok: true, status: 200, body: { ok: true, said: "The release of 0.8.1 is prepared." } },
  });
  p.drawBoard();
  await settle();
  p.press("current").click();
  r.hold = true;
  r.fail = { ok: false, status: 502, body: { error: "Obeya cannot reach the factory's records just now. Try again soon." } };
  byText(p.d, "#obeya-confirm .obeya-btn", "Prepare patch 0.8.1").click();
  await settle();
  assert.equal(p.press("current").disabled, true, "no second Prepare from the stale offer");
  assert.equal(p.press("current").textContent, "Preparing…");
  r.hold = false;
  r.free();
  await settle();
  assert.equal(p.press("current").getAttribute("aria-busy"), null, "a read that fails ends the busy state too");
  assert.equal(p.press("current").textContent, "Prepare patch");
});

test("a board drawn again on each releases answer does not read the releases in a loop", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const r = heldReads(offers());
  const p = await openPage({ "GET /releases": r.answer });
  rel.onReleases(() => p.drawBoard());
  const before = r.reads;
  p.drawBoard();
  await settle(600);
  assert.ok(r.reads - before <= 2, "read " + (r.reads - before) + " times");
  assert.equal(p.sheet.querySelectorAll(".obeya-rel-press").length, 2, "the board drawn on the answer has its presses");
});

test("a release press closes the question only while it still holds its own", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  let answer;
  const p = await openPage({
    "GET /releases": { ok: true, status: 200, body: board(offers()) },
    "POST /releases/prepare": () => new Promise((res) => (answer = res)),
  });
  p.drawBoard();
  await settle();
  p.press("current").click();
  byText(p.d, "#obeya-confirm .obeya-btn", "Prepare patch 0.8.1").click();
  await settle();
  const dlg = p.d.getElementById("obeya-confirm");
  const other = p.d.createElement("h2");
  other.textContent = "Another question";
  dlg.replaceChildren(other);
  answer({ ok: true, status: 200, body: { ok: true, said: "The release of 0.8.1 is prepared." } });
  await settle();
  assert.equal(dlg.open, true, "another question is left open");
  assert.equal(dlg.textContent, "Another question");
});

test("a board drawn again on each releases answer, however late, does not read the releases in a loop", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const r = heldReads(offers());
  const p = await openPage({ "GET /releases": r.answer });
  // A board that redraws after an await of its own, past any short window.
  rel.onReleases(() => setTimeout(() => p.drawBoard(), 400));
  await settle(500);
  const before = r.reads;
  p.drawBoard();
  await settle(2200);
  assert.ok(r.reads - before <= 1, "read " + (r.reads - before) + " times in 2.2 s");
  assert.equal(p.sheet.querySelectorAll(".obeya-rel-press").length, 2);
});

test("a change of the board's columns soon after an answer reads the releases again", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const r = heldReads(offers());
  const p = await openPage({ "GET /releases": r.answer });
  p.drawBoard({ current: [406], next: [407] });
  await settle(400);
  await rel.readReleases(p.ctx);
  const before = r.reads;
  // A ticket moves into current 80 ms after the answer, and its release is no longer ready.
  r.body = offers({ prepare: { can: false, why: "1 open." } });
  await settle(80);
  p.drawBoard({ current: [406, 407], next: [] });
  await settle(300);
  assert.equal(r.reads - before, 1, "the moved board is read once");
  assert.equal(p.press("current").textContent, "Prepare patch 0.8.1");
  assert.equal(p.press("current").disabled, true, "the press says what industry says after the move");
  assert.equal(p.col("current").querySelector(".obeya-ms-release-why").textContent, "1 open.");
});

test("the board opened again reads the releases again, even drawn the same", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const r = heldReads(offers());
  const p = await openPage({ "GET /releases": r.answer });
  p.sheet.showModal();
  p.drawBoard();
  await settle(400);
  const before = r.reads;
  p.drawBoard();
  await settle(300);
  assert.equal(r.reads, before, "the same board while the sheet stays open asks nothing");
  p.sheet.close();
  p.sheet.replaceChildren();
  await settle();
  p.sheet.showModal();
  p.drawBoard();
  await settle(300);
  assert.equal(r.reads - before, 1);
});

test("a release press whose ask throws lets its question go and is not left busy", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const p = await openPage({
    "GET /releases": { ok: true, status: 200, body: board(offers()) },
    "POST /releases/prepare": () => Promise.reject(new Error("port closed")),
  });
  p.drawBoard();
  await settle();
  p.press("current").click();
  byText(p.d, "#obeya-confirm .obeya-btn", "Prepare patch 0.8.1").click();
  await settle();
  const dlg = p.d.getElementById("obeya-confirm");
  assert.equal(dlg.open, false, "the question is let go");
  assert.equal(p.press("current").getAttribute("aria-busy"), null);
  assert.equal(p.press("current").disabled, false);
  assert.deepEqual(p.toasts, ["Cannot read the factory now."], "the toast says the factory cannot be reached");
  const esc = new p.w.Event("cancel", { cancelable: true });
  dlg.dispatchEvent(esc);
  assert.equal(esc.defaultPrevented, false, "Escape is not held after the ask");
});

test("while a press is out, Escape on another question drawn in the confirm host is not held", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  let answer;
  const p = await openPage({
    "GET /releases": { ok: true, status: 200, body: board(offers()) },
    "POST /releases/prepare": () => new Promise((res) => (answer = res)),
  });
  p.drawBoard();
  await settle();
  p.press("current").click();
  byText(p.d, "#obeya-confirm .obeya-btn", "Prepare patch 0.8.1").click();
  await settle();
  const dlg = p.d.getElementById("obeya-confirm");
  const own = new p.w.Event("cancel", { cancelable: true });
  dlg.dispatchEvent(own);
  assert.equal(own.defaultPrevented, true, "its own question is held");
  const other = p.d.createElement("h2");
  other.textContent = "Delete this pin?";
  dlg.replaceChildren(other);
  const esc = new p.w.Event("cancel", { cancelable: true });
  dlg.dispatchEvent(esc);
  assert.equal(esc.defaultPrevented, false);
  answer({ ok: true, status: 200, body: { ok: true, said: "The release of 0.8.1 is prepared." } });
  await settle();
});

/** The prototype's first drawing of the Milestones view: three columns, each a skeleton. */
const skeletonBoard = (p) => {
  p.sheet.replaceChildren();
  const cols = p.d.createElement("div");
  cols.className = "obeya-board-cols";
  for (let i = 0; i < 3; i++) {
    const col = p.d.createElement("div");
    col.className = "obeya-board-col";
    col.innerHTML = `<div class="obeya-skel-wrap obeya-tall" aria-busy="true"><div class="obeya-skel"></div></div>`;
    cols.append(col);
  }
  p.sheet.append(cols);
};

test("a board drawn in two steps on each answer, its columns then their tickets, does not read the releases in a loop", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const r = heldReads(offers());
  const p = await openPage({ "GET /releases": r.answer });
  let redraws = 0;
  rel.onReleases(() => {
    if (++redraws > 60) return;
    p.drawBoard();
    setTimeout(() => p.drawBoard({ current: [406], next: [407] }), 100);
  });
  p.drawBoard({ current: [406], next: [407] });
  await settle(400);
  const before = r.reads;
  await settle(2000);
  assert.ok(r.reads - before <= 1, "read " + (r.reads - before) + " times in 2 s");
  assert.equal(p.sheet.querySelectorAll(".obeya-rel-press").length, 2);
});

test("a board that shows a skeleton and draws its columns later on each answer does not read the releases in a loop", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const r = heldReads(offers());
  const p = await openPage({ "GET /releases": r.answer });
  let redraws = 0;
  rel.onReleases(() => {
    if (++redraws > 60) return;
    skeletonBoard(p);
    setTimeout(() => p.drawBoard({ current: [406] }), 450);
  });
  p.drawBoard({ current: [406] });
  await settle(1200);
  const before = r.reads;
  await settle(2000);
  assert.ok(r.reads - before <= 1, "read " + (r.reads - before) + " times in 2 s");
});

test("a ticket moved out reads the releases again, and moved back to a drawing already read asks nothing until the sheet shuts", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const r = heldReads(offers());
  const p = await openPage({ "GET /releases": r.answer });
  p.sheet.showModal();
  p.drawBoard({ current: [406, 407] });
  await settle(400);
  const before = r.reads;
  r.body = offers({ prepare: { can: false, why: "Nothing to release." } });
  p.drawBoard({ current: [406], next: [407] });
  await settle(300);
  assert.equal(r.reads - before, 1, "a drawing not drawn before reads once");
  assert.equal(p.press("current").disabled, true);
  r.body = offers();
  p.drawBoard({ current: [406, 407] });
  await settle(300);
  assert.equal(r.reads - before, 1, "a drawing already drawn while the sheet is open asks nothing, whatever the answers said");
  p.sheet.close();
  p.sheet.showModal();
  p.drawBoard({ current: [406, 407] });
  await settle(300);
  assert.equal(r.reads - before, 2, "opened again, the board reads again");
  assert.equal(p.press("current").disabled, false, "and says what industry says now");
});

test("the board shut and opened again in one task reads the releases again", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const r = heldReads(offers());
  const p = await openPage({ "GET /releases": r.answer });
  p.sheet.showModal();
  p.drawBoard();
  await settle(400);
  const before = r.reads;
  p.sheet.close();
  p.sheet.replaceChildren();
  p.sheet.showModal();
  p.drawBoard();
  await settle(300);
  assert.equal(r.reads - before, 1);
});

test("a board drawn in two steps on each answer does not read the releases in a loop when the answers keep changing", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  // Each read answers other releases than the last: a roll that moves on,
  // say, or two answers taking turns.
  let reads = 0;
  const p = await openPage({ "GET /releases": () => ({ ok: true, status: 200, body: board(offers({ version: "0.8." + (++reads % 2 ? 1 : 2) })) }) });
  let redraws = 0;
  rel.onReleases(() => {
    if (++redraws > 60) return;
    p.drawBoard();
    setTimeout(() => p.drawBoard({ current: [406], next: [407] }), 100);
  });
  p.drawBoard({ current: [406], next: [407] });
  await settle(600);
  const before = reads;
  await settle(2000);
  assert.ok(reads - before <= 1, "read " + (reads - before) + " times in 2 s");
  assert.equal(p.sheet.querySelectorAll(".obeya-rel-press").length, 2);
});
