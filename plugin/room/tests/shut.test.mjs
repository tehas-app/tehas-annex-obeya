// A page shut while a read of the releases is still out: what lands after
// it touches nothing of the page and throws nothing (the oracle's gate saw
// "Cannot read properties of null (reading '_location')" thrown unawaited
// once the Milestones scenario's window had closed). The window is the
// oracle's jsdom, as in milestones.test.mjs; where the oracle is not
// installed the tests stay aside and say so.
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

const BOARD = {
  slots: [
    { slot: "current", title: "0.8 Hiljainen Hirvi", units: [] },
    { slot: "next", title: "0.9 Ripeä Ilves", units: [] },
  ],
  basis: "b1",
};
const READ = { ok: true, status: 200, body: BOARD };
const UNREAD = { ok: false, status: 502, body: { error: "Obeya cannot reach the factory's records just now." } };
const settle = (n = 30) => new Promise((r) => setTimeout(r, n));

// What throws with no one awaiting it, heard here so it fails the test by name.
const thrown = [];
process.on("unhandledRejection", (e) => thrown.push(e instanceof Error ? e.message : String(e)));

/**
 * A page whose reads of the releases wait until the test lets each go.
 * @param {string} at
 */
function openPage(at = "/") {
  const dom = new JSDOM(`<!doctype html><html><head><base href="/app/"></head><body><header class="topbar">
<button class="obeya-nav-btn" id="obeya-milestones" type="button" aria-expanded="false" aria-controls="obeya-mega"></button></header>
<div class="obeya-scrim" id="obeya-scrim" hidden></div><div class="obeya-mega" id="obeya-mega" role="region" hidden></div>
<dialog class="obeya-sheet" id="obeya-sheet"></dialog><dialog id="obeya-confirm"></dialog></body></html>`, { url: "http://127.0.0.1:9/app" + at, pretendToBeVisual: true });
  const w = dom.window;
  globalsOf(w);
  w.HTMLDialogElement.prototype.showModal = function () { this.setAttribute("open", ""); };
  w.HTMLDialogElement.prototype.close = function () { if (this.hasAttribute("open")) { this.removeAttribute("open"); this.dispatchEvent(new w.Event("close")); } };
  rel.forgetReleases();
  ms.closeMenu({ document: w.document });
  const sent = [], held = [];
  let shut = false;
  const source = {
    request(method, path) {
      sent.push((shut ? "after shut " : "") + method + " " + path);
      if (path === "/releases") return new Promise((r) => held.push(r));
      return Promise.resolve({ ok: true, status: 200, body: { tickets: [] } });
    },
    get(path) { return this.request("GET", path); },
  };
  const ctx = { document: w.document, store: { state: { phase: "ready" } }, source, toast() {}, confirm: async () => false };
  const let_go = (a) => { for (const r of held.splice(0)) r(a); };
  const close = () => { shut = true; w.close(); };
  return { w, ctx, d: w.document, sent, held, let_go, close, sheet: w.document.getElementById("obeya-sheet"), btn: w.document.getElementById("obeya-milestones") };
}

test("a read of the releases that lands after the page shut throws nothing and draws nothing", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  for (const answer of [READ, UNREAD]) {
    thrown.length = 0;
    const p = openPage("/?view=milestones");
    ms.mountMilestones(p.ctx);
    rel.mountReleases(p.ctx);
    await settle();
    // The first read lands; then the menu asks again, and the page shuts while that one is out.
    p.let_go(READ);
    await settle();
    p.btn.click();
    await settle();
    assert.ok(p.held.length > 0, "a read is out when the page shuts");
    p.close();
    p.let_go(answer);
    await settle(60);
    assert.deepEqual(thrown, [], "nothing throws unawaited once the page is gone (" + answer.status + ")");
  }
});

test("a read asked while the page is open and landing after it shut is taken by no one", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  thrown.length = 0;
  const p = openPage("/?view=milestones");
  ms.mountMilestones(p.ctx);
  await settle();
  p.let_go(READ);
  await settle();
  const out = rel.readReleases(p.ctx);
  p.close();
  p.let_go(UNREAD);
  await assert.doesNotReject(out, "the read itself ends without throwing");
  await settle();
  assert.deepEqual(thrown, []);
});

test("the presses ask for no read once the page that drew the board has shut", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  thrown.length = 0;
  const p = openPage("/?view=milestones");
  ms.mountMilestones(p.ctx);
  rel.mountReleases(p.ctx);
  await settle();
  p.let_go(READ);
  await settle();
  // A board drawn as U1 draws it: a new drawing asks for a read a moment later.
  p.sheet.setAttribute("open", "");
  const col = p.d.createElement("section");
  col.className = "obeya-board-col";
  col.innerHTML = `<div class="obeya-ms-top"><h3>0.9 Ripeä Ilves</h3><span class="obeya-ms-when">next</span></div><ol><li data-obeya-n="7">T7</li></ol>`;
  p.sheet.append(col);
  await Promise.resolve();
  p.close();
  await settle(250);
  p.let_go(READ);
  await settle();
  assert.deepEqual(p.sent.filter((s) => s.startsWith("after shut")), [], "no read is asked after the page shut");
  assert.deepEqual(thrown, []);
});

const OFF = { mode: "off", state: "off", at: null, why: "A person prepares each release: rolling forward is off.", auto: false };
const OFFERS = {
  minor: { version: "0.9.0", state: "none", prepare: { can: false, why: "7 tickets in 0.9 are still open." }, release: { can: false, why: "Prepare the release first." }, pull: null, changes: [], notes: null, uat: null, roll: OFF },
  patch: { version: "0.8.1", state: "none", prepare: { can: true, why: null }, release: { can: false, why: "Prepare the release first." }, pull: null, changes: [], notes: null, uat: null, roll: OFF },
};
const PRESSES = { ok: true, status: 200, body: { ...BOARD, release: OFFERS } };

/**
 * A page with the presses mounted on a board drawn as U1 draws it, whose
 * asks wait until the test lets each go: `hold` names the asks held.
 * @param {string[]} hold
 */
async function openBoard(hold) {
  const p = openPage("/?view=milestones");
  const held = new Map();
  const toasts = [];
  const asked = p.ctx.source.request.bind(p.ctx.source);
  p.ctx.source.request = (method, path, body) => {
    const key = method + " " + path;
    if (!hold.includes(key)) return asked(method, path, body);
    p.sent.push((p.w.document ? "" : "after shut ") + key);
    return new Promise((r) => held.set(key, r));
  };
  p.ctx.toast = (s) => toasts.push(s);
  rel.mountReleases(p.ctx);
  await settle();
  p.let_go(PRESSES);
  await settle();
  p.sheet.setAttribute("open", "");
  const col = p.d.createElement("section");
  col.className = "obeya-board-col";
  col.innerHTML = `<div class="obeya-ms-top"><h3>0.8 Hiljainen Hirvi</h3><span class="obeya-ms-when">current</span></div><ol></ol>`;
  p.sheet.append(col);
  await settle();
  p.let_go(PRESSES);
  await settle();
  const go = (key, a) => { const r = held.get(key); held.delete(key); r?.(a); };
  return { ...p, col, toasts, go };
}

/** Presses Prepare on the current column and says yes. @param {any} p */
function prepare(p) {
  p.col.querySelector(".obeya-rel-press").click();
  [...p.d.querySelectorAll("#obeya-confirm .obeya-btn")].find((b) => b.textContent.includes("Prepare patch")).click();
}

test("a press answered after the page shut asks no read and says nothing", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  thrown.length = 0;
  const p = await openBoard(["POST /releases/prepare"]);
  prepare(p);
  await settle();
  assert.ok(p.sent.includes("POST /releases/prepare"), "the press is out when the page shuts");
  p.close();
  p.go("POST /releases/prepare", { ok: true, status: 200, body: { ok: true, said: "The release of 0.8.1 is prepared." } });
  await settle(60);
  assert.deepEqual(p.sent.filter((s) => s.startsWith("after shut")), [], "no read is asked after the page shut");
  assert.deepEqual(p.toasts, [], "nothing is said on a page that is gone");
  assert.deepEqual(thrown, []);
});

test("a read of the tickets for the menu that throws is not left unheard", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  thrown.length = 0;
  const p = openPage("/");
  const asked = p.ctx.source.request.bind(p.ctx.source);
  p.ctx.source.request = (method, path, body) => (path === "/tickets" ? Promise.reject(new Error("the port shut")) : asked(method, path, body));
  ms.mountMilestones(p.ctx);
  await settle();
  p.let_go(READ);
  await settle();
  p.btn.click();
  await settle(60);
  assert.equal(p.d.getElementById("obeya-mega").hidden, false, "the menu is open");
  assert.deepEqual(thrown, [], "nothing throws unawaited");
  p.let_go(READ);
  p.close();
});

/**
 * Hears every read of the page's address once its window has shut: the
 * page's view of its window answers as the window does, and counts each
 * read of the address made after the shut. @param {any} p
 */
function watchAddress(p) {
  const after = [];
  const w = p.w;
  const seen = new Proxy(w, {
    get(t, k) {
      if (k === "location" && !t.document) after.push(String(new Error("the address read after the shut").stack));
      const v = Reflect.get(t, k, t);
      return typeof v === "function" && k !== "constructor" ? v.bind(t) : v;
    },
  });
  Object.defineProperty(p.d, "defaultView", { configurable: true, get: () => seen });
  return after;
}

/**
 * The room's loader as app.ts has it: each part mounted in turn, and one
 * that throws said in the console as a part that would not load.
 * @param {any} ctx @param {[string, (ctx: any) => void][]} parts @param {string[]} log
 */
function loadParts(ctx, parts, log) {
  for (const [name, mount] of parts) {
    try {
      mount(ctx);
    } catch (e) {
      log.push(name + " would not load " + (e instanceof Error ? e.message : String(e)));
    }
  }
}

test("a page shut while the releases are read and before Milestones mounts reads no address and loads every part", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  thrown.length = 0;
  const p = openPage("/?view=milestones");
  const after = watchAddress(p);
  const log = [];
  // The presses mount and ask for the releases; the window shuts while that read is out.
  loadParts(p.ctx, [["releases", rel.mountReleases]], log);
  await settle();
  assert.ok(p.held.length > 0, "a read is out when the page shuts");
  p.close();
  // The loader goes on to Milestones on the page that is gone, and then the read lands.
  loadParts(p.ctx, [["milestones", ms.mountMilestones]], log);
  p.let_go(READ);
  await settle(60);
  assert.deepEqual(log, [], "no part would not load");
  assert.deepEqual(after, [], "nothing reads the address of the shut window");
  assert.deepEqual(p.sent.filter((s) => s.startsWith("after shut")), [], "no read is asked after the page shut");
  assert.deepEqual(thrown, []);
});

test("Milestones and the presses mounted on a page already shut ask for nothing and read no address", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  thrown.length = 0;
  const p = openPage("/?view=milestones");
  const after = watchAddress(p);
  const log = [];
  p.close();
  loadParts(p.ctx, [["releases", rel.mountReleases], ["milestones", ms.mountMilestones]], log);
  await settle(60);
  p.let_go(UNREAD);
  await settle();
  assert.deepEqual(log, []);
  assert.deepEqual(after, []);
  assert.deepEqual(p.sent, [], "nothing is asked of a page that is gone");
  assert.deepEqual(thrown, []);
});

test("a write of the address after the page shut is not followed by Milestones", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  thrown.length = 0;
  const route = await import(new URL("../dist/view/route.js", import.meta.url).href);
  const p = openPage("/?view=milestones");
  const after = watchAddress(p);
  ms.mountMilestones(p.ctx);
  await settle();
  p.let_go(UNREAD);
  await settle();
  // Another part kept the location and history it was given, and writes on them once the window is gone.
  const loc = p.w.location, hist = p.w.history;
  const was = route.routeFromLocation(loc, "/app");
  p.close();
  assert.doesNotThrow(() => route.writeRoute(hist, loc, { ...was, view: null }, "push", "/app"), "the write is not thrown back at its writer");
  await settle(60);
  assert.deepEqual(after, [], "nothing reads the address of the shut window");
  assert.deepEqual(p.sent.filter((s) => s.startsWith("after shut")), []);
  assert.deepEqual(thrown, []);
});
