// The blueprint's question when its page is gone or a read goes wrong: a
// page the kit tears down without ending the part reads and says nothing
// more; a read that hangs, or answers with no view in it, is tried again;
// a lasting refusal is not; and a reply the annex says is sent already
// does not say it is sent and not sent at once. The window is the
// oracle's jsdom, as in the blueprint's other tests.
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
  const why = "the oracle's jsdom is not installed here (npm ci --ignore-scripts in prototype/oracle)";
  if (process.env.CI) assert.fail(why + ", and under CI these tests must run");
  t.skip(why);
  return false;
}

const PAGE = `<!doctype html><html><head><base href="/app/"></head><body>
<div id="obeya-stream"></div><div id="obeya-presses"></div>
<dialog id="obeya-confirm"></dialog><dialog id="obeya-sheet"></dialog></body></html>`;

let w = null;
function win() {
  if (!w) {
    w = new JSDOM(PAGE, { url: "http://127.0.0.1:9/app/t/443", pretendToBeVisual: true }).window;
    for (const k of ["window", "document", "Node", "Element", "HTMLElement", "DocumentFragment", "Text", "Comment", "SVGElement", "MutationObserver", "Event", "MouseEvent"]) globalThis[k] = w[k] ?? w;
    const D = w.HTMLDialogElement.prototype;
    if (typeof D.showModal !== "function") D.showModal = function () { this.setAttribute("open", ""); };
    if (typeof D.close !== "function") D.close = function () { this.removeAttribute("open"); this.dispatchEvent(new w.Event("close")); };
  }
  return w;
}
const mod = (name) => {
  win();
  return import(new URL("../dist/view/" + name, import.meta.url).href);
};
const tick = (ms = 10) => new Promise((r) => setTimeout(r, ms));

const QUESTION = { answers: [{ label: "Update this issue", choice: "update" }, { label: "End this planning session", choice: "end" }], why: null };
const ACTIONS = [{ kind: "hold", text: "Hold", enabled: true }, { kind: "reply", text: "Reply to the planner", enabled: true, why: null }];
const LOG = [{ who: "tehas", kind: "question", text: "q1" }];
const view = (pending = null, logbook = LOG) => ({ issue: 443, question: QUESTION, actions: ACTIONS, pending, logbook: [...logbook] });
/** The same view with no logbook at all. */
const bare = (pending = null) => ({ issue: 443, question: QUESTION, actions: ACTIONS, pending });

/** A page context whose source answers with `fn`, keeping what it was asked. */
function ctxBy(fn) {
  const asked = [];
  const toasts = [];
  const source = {
    request: async (m, p, body) => {
      asked.push([m, p, body === undefined ? undefined : JSON.parse(body)]);
      const a = await fn(m, p, body === undefined ? undefined : JSON.parse(body));
      return a ?? { ok: false, status: 404, body: null };
    },
    get: (p) => source.request("GET", p),
  };
  const ctx = { document: w.document, store: { state: { login: "alice", phase: "ready", needs: [] }, actions: { patch() {} } }, source, toast: (x) => toasts.push(x), confirm: async () => false };
  return { ctx, asked, toasts };
}
const acts = (asked) => asked.filter(([, p]) => p === "/t/443/act").map(([, , b]) => b);
const reads = (asked) => asked.filter(([m, p]) => m === "GET" && p === "/t/443/view");
const pressOf = (where, label) => [...where.children].find((b) => b.textContent === label);
const shown = (where) => [...where.children].map((b) => [b.textContent, b.disabled]);
/** The number a read starting now takes; 0 where the part offers none. */
const numberOf = (bp, ctx) => (typeof bp.ticketRead === "function" ? bp.ticketRead(ctx) : 0);

/** Ends a test: the part, the row and the dialog. */
function clean(bp) {
  bp.unmountBlueprint();
  w.document.getElementById("obeya-presses").replaceChildren();
  const dlg = w.document.getElementById("obeya-confirm");
  if (dlg.open) dlg.close();
  dlg.replaceChildren();
}

/** Sends a reply through the page's form. */
async function reply(bp, ctx, words) {
  const f = bp.askReply(ctx, 443);
  f.querySelector("textarea").value = words;
  f.dispatchEvent(new w.Event("submit", { cancelable: true }));
  await tick(30);
  return f;
}

const ALREADY = { ok: false, status: 409, body: { error: "That is sent already. The factory acts on it at its next look. Your reply to the planner is sent.", say: "Your reply to the planner is sent." } };

/** A page of its own, torn down as the kit tears one down: its window closed, the part not ended. */
function ownPage() {
  const own = new JSDOM(PAGE, { url: "http://127.0.0.1:9/app/t/443", pretendToBeVisual: true }).window;
  return { doc: own.document, close: () => own.close() };
}

test("a page torn down without ending the part reads no more, and an answer that lands later says nothing", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  let gone = false;
  let free = null;
  const held = new Promise((r) => (free = r));
  const { ctx, asked, toasts } = ctxBy(async (m, p, b) => {
    if (p === "/t/443/act" && b.choice === "Update this issue") return { ok: true, status: 200, body: { view: view() } };
    // The other answer waits until the page is gone, and then fails as a closed port does.
    if (p === "/t/443/act") return held.then(() => ({ ok: false, status: 0, body: null }));
    if (p === "/t/443/view") return new Promise((r) => setTimeout(() => r(gone ? { ok: false, status: 0, body: null } : { ok: false, status: 503, body: null }), 100));
    return null;
  });
  const page = ownPage();
  ctx.document = page.doc;
  bp.mountBlueprint(ctx);
  const row = w.document.getElementById("obeya-presses");
  row.replaceChildren(...bp.questionPresses(ctx, 443, view(), numberOf(bp, ctx)));
  pressOf(row, "Update this issue").click();
  await tick(20);
  pressOf(row, "End this planning session").click();
  for (let i = 0; i < 40 && reads(asked).length < 2; i++) await tick(50);
  assert.ok(reads(asked).length >= 2, "the read is tried again while the page is up");
  gone = true;
  page.close();
  const at = reads(asked).length;
  free();
  await tick(3000);
  console.log("# reads at teardown", at, "reads 3 s later", reads(asked).length, "toasts", JSON.stringify(toasts));
  assert.equal(reads(asked).length, at, "nothing reads once the page is gone");
  assert.deepEqual(toasts, [], "an answer that lands once the page is gone says nothing");
  clean(bp);
});

test("a read after a take that never answers is tried again once its time is up", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  const { ctx, asked } = ctxBy((m, p) => {
    if (p === "/t/443/act") return { ok: true, status: 200, body: { view: view() } };
    if (p !== "/t/443/view") return null;
    if (reads(asked).length === 1) return new Promise(() => {});
    return { ok: true, status: 200, body: view(null, [...LOG, ...LOG]) };
  });
  bp.mountBlueprint(ctx);
  const row = w.document.getElementById("obeya-presses");
  row.replaceChildren(...bp.questionPresses(ctx, 443, view(), numberOf(bp, ctx)));
  pressOf(row, "Update this issue").click();
  await tick(50);
  assert.deepEqual(shown(row)[0], [bp.SENT, true], "held while the read hangs");
  // The read waits as long as any ask, past the relay's own limit.
  for (let i = 0; i < 200 && reads(asked).length < 2; i++) await tick(250);
  await tick(50);
  console.log("# reads", reads(asked).length, "row", JSON.stringify(shown(row)));
  assert.equal(reads(asked).length, 2, "the hanging read is given up and tried again");
  assert.deepEqual(shown(row)[0], ["Update this issue", false], "the answered read lets it go");
  clean(bp);
});

test("a read answered with no view in it is tried again", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  const { ctx, asked } = ctxBy((m, p) => {
    if (p === "/t/443/act") return { ok: true, status: 200, body: { view: view() } };
    if (p !== "/t/443/view") return null;
    if (reads(asked).length === 1) return { ok: true, status: 200, body: { error: "upstream said nothing" } };
    return { ok: true, status: 200, body: view(null, [...LOG, ...LOG]) };
  });
  bp.mountBlueprint(ctx);
  const row = w.document.getElementById("obeya-presses");
  row.replaceChildren(...bp.questionPresses(ctx, 443, view(), numberOf(bp, ctx)));
  pressOf(row, "Update this issue").click();
  for (let i = 0; i < 40 && reads(asked).length < 2; i++) await tick(50);
  await tick(50);
  console.log("# reads", reads(asked).length, "row", JSON.stringify(shown(row)));
  assert.equal(reads(asked).length, 2, "tried again");
  assert.deepEqual(shown(row)[0], ["Update this issue", false], "the answered read lets it go");
  clean(bp);
});

test("a read refused for good, as a removed ticket is, is not tried again", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  const { ctx, asked } = ctxBy((m, p) => (p === "/t/443/act" ? { ok: true, status: 200, body: { view: view() } } : { ok: false, status: 404, body: { error: "There is no ticket #443." } }));
  bp.mountBlueprint(ctx);
  const row = w.document.getElementById("obeya-presses");
  row.replaceChildren(...bp.questionPresses(ctx, 443, view(), numberOf(bp, ctx)));
  pressOf(row, "Update this issue").click();
  await tick(2500);
  console.log("# 404 reads in 2.5 s", reads(asked).length);
  assert.equal(reads(asked).length, 1, "read once");
  assert.deepEqual(shown(row)[0], [bp.SENT, true], "and the press still reads as sent");
  clean(bp);
});

test("a reply the annex says is sent already does not say it is sent and not sent at once", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  const { ctx } = ctxBy((m, p) => (p === "/t/443/act" ? ALREADY : p === "/t/443/view" ? { ok: true, status: 200, body: view({ kind: "reply", choice: null, at: 5, stale: false }) } : null));
  bp.mountBlueprint(ctx);
  const f = await reply(bp, ctx, "new words");
  const said = f.querySelector(".obeya-reply-said").textContent;
  console.log("# said", JSON.stringify(said));
  assert.ok(said.startsWith(ALREADY.body.error), "the annex's own words are said");
  assert.doesNotMatch(said, /is sent\. These words were not sent/, "no sentence takes back the one before it");
  assert.match(bp.REPLY_NOT_SENT, /new words/i, "the words not sent are named as the new ones");
  clean(bp);
});

test("the words a reply was refused are said not sent with no place on the page named, in the form and in a toast", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  const answered = { ok: true, status: 200, body: view({ kind: "reply", choice: null, at: 5, stale: false }) };
  const { ctx } = ctxBy((m, p) => (p === "/t/443/act" ? ALREADY : p === "/t/443/view" ? answered : null));
  bp.mountBlueprint(ctx);
  const f = await reply(bp, ctx, "new words");
  const said = f.querySelector(".obeya-reply-said");
  const words = f.querySelector("textarea");
  // The said line comes after the words in the form, and the same line is a toast when the form is closed.
  assert.ok(words.compareDocumentPosition(said) & w.Node.DOCUMENT_POSITION_FOLLOWING, "the said line follows the words");
  assert.ok(said.textContent.endsWith(bp.REPLY_NOT_SENT), "the form says the new words were not sent");
  assert.doesNotMatch(bp.REPLY_NOT_SENT, /\b(below|above|under|over)\b/i, "and names no place, true in the form and in a toast alike");
  clean(bp);

  let letGo = null;
  const held = new Promise((r) => (letGo = r));
  const two = ctxBy(async (m, p) => (p === "/t/443/act" ? (await held, ALREADY) : p === "/t/443/view" ? answered : null));
  bp.mountBlueprint(two.ctx);
  const g = bp.askReply(two.ctx, 443);
  g.querySelector("textarea").value = "more words";
  g.dispatchEvent(new w.Event("submit", { cancelable: true }));
  await tick(10);
  w.document.getElementById("obeya-confirm").close();
  letGo();
  await tick(30);
  const toast = two.toasts.find((x) => x.endsWith(bp.REPLY_NOT_SENT));
  assert.ok(toast, "a closed form says it in a toast");
  assert.doesNotMatch(toast, /\b(below|above)\b/i, "and the toast points at nothing on the page");
  clean(bp);
});

test("the opening words of the blueprint's part keep the width of the file", async () => {
  const { readFileSync } = await import("node:fs");
  const src = readFileSync(new URL("../src/view/blueprint.ts", import.meta.url), "utf8").split("\n");
  const head = [];
  for (const line of src) {
    if (!line.startsWith("//")) break;
    head.push(line);
  }
  assert.ok(head.length > 10, "the part opens with its words");
  const wide = head.map((l, i) => [i + 1, l.length]).filter(([, n]) => n > 80);
  assert.deepEqual(wide, [], "no line of the opening words is wider than 80 columns");
});
