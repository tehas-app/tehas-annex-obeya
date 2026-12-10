// The blueprint's question when an answer is late or refused: a reply the
// annex says is sent already keeps the person's new words and says they
// were not sent; a press it says is sent already is followed as a taken
// one; the read after a take that fails is tried again; and a read
// numbered under an earlier mount never lets a press taken since go. The
// window is the oracle's jsdom, as in the blueprint's other tests.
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

test("new words of a reply the annex says is sent already stay in the open form, said not sent", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  const { ctx, asked, toasts } = ctxBy((m, p) => (p === "/t/443/act" ? ALREADY : p === "/t/443/view" ? { ok: true, status: 200, body: view({ kind: "reply", choice: null, at: 5, stale: false }) } : null));
  bp.mountBlueprint(ctx);
  const row = w.document.getElementById("obeya-presses");
  row.replaceChildren(...bp.questionPresses(ctx, 443, view(), numberOf(bp, ctx)));
  pressOf(row, "Reply to the planner").click();
  const dlg = w.document.getElementById("obeya-confirm");
  const f = dlg.querySelector("form");
  const words = "<script>alert(1)</script> new words ‏مرحبا 🎉";
  f.querySelector("textarea").value = words;
  f.dispatchEvent(new w.Event("submit", { cancelable: true }));
  await tick(50);
  assert.ok(dlg.open && f.parentNode === dlg, "the form stays open");
  assert.equal(f.querySelector("textarea").value, words, "the words stay");
  const said = f.querySelector(".obeya-reply-said").textContent;
  assert.ok(said.startsWith(ALREADY.body.error), "the annex's own words are said");
  assert.ok(said.endsWith(bp.REPLY_NOT_SENT), "and that these words were not sent");
  assert.equal(f.querySelectorAll("script").length, 0, "the words are text");
  assert.deepEqual(toasts, []);
  assert.deepEqual(shown(row)[2], [bp.SENT, true], "the press reads as sent");
  // Sent again from the form: not sent, the reply waits.
  f.dispatchEvent(new w.Event("submit", { cancelable: true }));
  await tick(30);
  assert.equal(f.querySelector(".obeya-reply-said").textContent, bp.REPLY_WAITS);
  assert.equal(acts(asked).length, 1);
  clean(bp);
});

test("an answer the annex says is sent already is followed as a taken one: the rows are told to read again", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  const already = { ok: false, status: 409, body: { error: "That is sent already. The factory acts on it at its next look." } };
  const { ctx, toasts } = ctxBy((m, p) => (p === "/t/443/act" ? already : null));
  bp.mountBlueprint(ctx);
  const sent = [];
  const heard = (e) => sent.push(e.detail.n);
  w.document.addEventListener(bp.QUESTION_SENT, heard);
  const sheet = w.document.getElementById("obeya-sheet");
  sheet.showModal();
  const row = w.document.getElementById("obeya-presses");
  row.replaceChildren(...bp.questionPresses(ctx, 443, view(), numberOf(bp, ctx)));
  pressOf(row, "End this planning session").click();
  await tick(50);
  w.document.removeEventListener(bp.QUESTION_SENT, heard);
  assert.deepEqual(shown(row)[1], [bp.SENT, true]);
  assert.deepEqual(sent, [443], "the rows are told to read the ticket again");
  assert.ok(!sheet.open, "the ticket view closes, as for a press taken");
  assert.deepEqual(toasts.filter((x) => x.startsWith("That is sent")), [], "no failure is said");
  if (sheet.open) sheet.close();
  clean(bp);
});

test("the read after a take that fails is tried again, and its answer lets the press go", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  let tries = 0;
  const { ctx, asked } = ctxBy((m, p) => {
    if (p === "/t/443/act") return { ok: true, status: 200, body: { view: view() } };
    if (p !== "/t/443/view") return null;
    tries += 1;
    if (tries === 1) return { ok: false, status: 503, body: null };
    if (tries === 2) throw new Error("down");
    return { ok: true, status: 200, body: view(null, [...LOG, ...LOG]) };
  });
  bp.mountBlueprint(ctx);
  const row = w.document.getElementById("obeya-presses");
  row.replaceChildren(...bp.questionPresses(ctx, 443, view(), numberOf(bp, ctx)));
  pressOf(row, "Update this issue").click();
  await tick(50);
  assert.deepEqual(shown(row)[0], [bp.SENT, true], "held while the read fails");
  for (let i = 0; i < 40 && reads(asked).length < 3; i++) await tick(50);
  await tick(30);
  assert.equal(reads(asked).length, 3, "the read is tried again until it is answered");
  assert.deepEqual(shown(row)[0], ["Update this issue", false], "the answered read lets it go");
  await tick(1200);
  assert.equal(reads(asked).length, 3, "and no read starts once it is answered");
  clean(bp);
});

test("a read that keeps failing is tried no more once the part has ended", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  const { ctx, asked } = ctxBy((m, p) => (p === "/t/443/act" ? { ok: true, status: 200, body: { view: view() } } : { ok: false, status: 503, body: null }));
  bp.mountBlueprint(ctx);
  const row = w.document.getElementById("obeya-presses");
  row.replaceChildren(...bp.questionPresses(ctx, 443, view(), numberOf(bp, ctx)));
  pressOf(row, "Update this issue").click();
  for (let i = 0; i < 40 && reads(asked).length < 2; i++) await tick(50);
  assert.ok(reads(asked).length >= 2, "tried again");
  bp.unmountBlueprint();
  const at = reads(asked).length;
  await tick(2500);
  assert.equal(reads(asked).length, at, "nothing is read once the part has ended");
  clean(bp);
});

test("a read numbered under an earlier mount, landing after a take since, does not let it go", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  const { ctx, asked } = ctxBy((m, p) => (p === "/t/443/act" ? { ok: true, status: 200, body: { view: view({ kind: "answer", choice: "update", at: 1000, stale: false }) } } : null));
  bp.mountBlueprint(ctx);
  for (let i = 0; i < 9; i++) numberOf(bp, ctx);
  const old = numberOf(bp, ctx);
  bp.mountBlueprint(ctx);
  const row = w.document.getElementById("obeya-presses");
  row.replaceChildren(...bp.questionPresses(ctx, 443, view(), numberOf(bp, ctx)));
  pressOf(row, "Update this issue").click();
  await tick(30);
  row.replaceChildren(...bp.questionPresses(ctx, 443, view(), old));
  assert.deepEqual(shown(row)[0], [bp.SENT, true], "the old read does not draw it on");
  pressOf(row, "Update this issue")?.click();
  row.children[0].click();
  await tick(30);
  assert.equal(acts(asked).length, 1, "the taken answer is not sent again");
  clean(bp);
});
