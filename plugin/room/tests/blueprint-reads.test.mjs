// The blueprint's question and the reads of the ticket view: every read
// takes a number as it starts, a taken press remembers the number of the
// next read to start after its answer (its release floor), and only a view
// from a read at or above that floor lets the press go. One law for each
// timing: a slow read started before the take that lands after it, for an
// answer and for a reply; an answer with no view; an answer that shows
// nothing pending; a second reply once the first was acted on; and the part
// ending while its own read is on its way. The window is the oracle's
// jsdom, as in the blueprint's other tests.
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

test("a read started before an answer was taken, landing after it, neither lets it go nor draws it on", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  const { ctx, asked } = ctxBy((m, p) => (p === "/t/443/act" ? { ok: true, status: 200, body: { view: view({ kind: "answer", choice: "update", at: 1000, stale: false }) } } : null));
  bp.mountBlueprint(ctx);
  const row = w.document.getElementById("obeya-presses");
  row.replaceChildren(...bp.questionPresses(ctx, 443, view(), numberOf(bp, ctx)));
  // A read starts, and its answer is late.
  const slow = numberOf(bp, ctx);
  pressOf(row, "Update this issue").click();
  await tick(30);
  assert.deepEqual(shown(row)[0], [bp.SENT, true]);
  row.replaceChildren(...bp.questionPresses(ctx, 443, view(), slow));
  assert.deepEqual(shown(row), [[bp.SENT, true], ["End this planning session", false], ["Reply to the planner", false]], "the slow read does not draw it on");
  pressOf(row, "Update this issue")?.click();
  row.children[0].click();
  await tick(30);
  assert.equal(acts(asked).length, 1, "the taken answer is not sent again");
  // A read started after the answer, which shows nothing pending, lets it go.
  row.replaceChildren(...bp.questionPresses(ctx, 443, view(), numberOf(bp, ctx)));
  assert.deepEqual(shown(row)[0], ["Update this issue", false]);
  clean(bp);
});

test("a read started before a reply was taken, landing after it, does not let it go, logbook or none", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  const words = "<b>use postgres</b> ‮שלום 🎉";
  const { ctx, asked } = ctxBy((m, p) => (p === "/t/443/act" ? { ok: true, status: 200, body: { view: bare({ kind: "reply", choice: null, at: 2000, stale: false }) } } : null));
  bp.mountBlueprint(ctx);
  const row = w.document.getElementById("obeya-presses");
  row.replaceChildren(...bp.questionPresses(ctx, 443, bare(), numberOf(bp, ctx)));
  const slow = numberOf(bp, ctx);
  await reply(bp, ctx, words);
  row.replaceChildren(...bp.questionPresses(ctx, 443, bare(), slow));
  assert.deepEqual(shown(row)[2], [bp.SENT, true], "the slow read does not draw it on");
  const f = await reply(bp, ctx, words);
  assert.equal(f.querySelector(".obeya-reply-said").textContent, bp.REPLY_WAITS);
  assert.deepEqual(acts(asked), [{ kind: "reply", text: words }], "sent once, as text");
  clean(bp);
});

test("an answer taken with no view starts a read at once, and that read lets it go", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  let answerRead = null;
  const { ctx, asked } = ctxBy((m, p) => (p === "/t/443/act" ? { ok: true, status: 200, body: { said: "ok" } } : p === "/t/443/view" ? new Promise((r) => (answerRead = r)) : null));
  bp.mountBlueprint(ctx);
  const row = w.document.getElementById("obeya-presses");
  row.replaceChildren(...bp.questionPresses(ctx, 443, view(), numberOf(bp, ctx)));
  pressOf(row, "End this planning session").click();
  await tick(30);
  assert.deepEqual(shown(row)[1], [bp.SENT, true]);
  assert.equal(reads(asked).length, 1, "one read starts after the answer");
  answerRead({ ok: true, status: 200, body: view(null, [...LOG, ...LOG]) });
  await tick(30);
  assert.deepEqual(shown(row), [["Update this issue", false], ["End this planning session", false], ["Reply to the planner", false]], "drawn from the read, the press on again");
  clean(bp);
});

test("an answer taken that shows nothing pending starts a read at once, and is not drawn on before it", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  let answerRead = null;
  const { ctx, asked } = ctxBy((m, p) => (p === "/t/443/act" ? { ok: true, status: 200, body: { view: view(null) } } : p === "/t/443/view" ? new Promise((r) => (answerRead = r)) : null));
  bp.mountBlueprint(ctx);
  const row = w.document.getElementById("obeya-presses");
  row.replaceChildren(...bp.questionPresses(ctx, 443, view(), numberOf(bp, ctx)));
  pressOf(row, "Update this issue").click();
  await tick(30);
  assert.deepEqual(shown(row)[0], [bp.SENT, true], "the answer's own view does not draw it on");
  assert.equal(reads(asked).length, 1, "one read starts after the answer");
  answerRead({ ok: true, status: 200, body: view(null, [...LOG, ...LOG]) });
  await tick(30);
  assert.deepEqual(shown(row)[0], ["Update this issue", false], "the read lets it go");
  pressOf(row, "Update this issue").click();
  await tick(30);
  assert.equal(acts(asked).length, 2, "the next question's Update is sent");
  clean(bp);
});

test("a second reply to the planner is sent once the first is acted on, even when its answer shows nothing pending", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  const { ctx, asked } = ctxBy((m, p) => (p === "/t/443/act" ? { ok: true, status: 200, body: { view: view(null, [...LOG, { who: "alice", kind: "reply", text: "x" }]) } } : p === "/t/443/view" ? { ok: true, status: 200, body: view(null, [...LOG, LOG[0], LOG[0]]) } : null));
  bp.mountBlueprint(ctx);
  const row = w.document.getElementById("obeya-presses");
  row.replaceChildren(...bp.questionPresses(ctx, 443, view(), numberOf(bp, ctx)));
  pressOf(row, "Reply to the planner").click();
  const dlg = w.document.getElementById("obeya-confirm");
  const f = dlg.querySelector("form.obeya-reply-form");
  f.querySelector("textarea").value = "first turn";
  f.dispatchEvent(new w.Event("submit", { cancelable: true }));
  await tick(50);
  assert.deepEqual(shown(row)[2], ["Reply to the planner", false], "the read after the answer lets the first go");
  const f2 = await reply(bp, ctx, "second turn");
  assert.equal(f2.querySelector(".obeya-reply-said").textContent, "");
  assert.deepEqual(acts(asked).map((b) => b.text), ["first turn", "second turn"]);
  clean(bp);
});

test("the part ended while its own read is on its way: the read's answer touches nothing", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  let answerRead = null;
  const { ctx, asked, toasts } = ctxBy((m, p) => (p === "/t/443/act" ? { ok: true, status: 200, body: { view: view(null) } } : p === "/t/443/view" ? new Promise((r) => (answerRead = r)) : null));
  bp.mountBlueprint(ctx);
  const row = w.document.getElementById("obeya-presses");
  row.replaceChildren(...bp.questionPresses(ctx, 443, view(), numberOf(bp, ctx)));
  pressOf(row, "Update this issue").click();
  await tick(30);
  assert.equal(reads(asked).length, 1, "the read is on its way");
  bp.unmountBlueprint();
  const before = row.innerHTML;
  answerRead({ ok: true, status: 200, body: view(null, [...LOG, ...LOG]) });
  await tick(30);
  assert.equal(row.innerHTML, before, "nothing on the page changed");
  assert.deepEqual(toasts, []);
  assert.equal(asked.length, 2, "nothing more is asked");
  assert.equal(bp.ticketRead(ctx), 0, "an ended part numbers no read");
  clean(bp);
});

test("a reader takes its read's number by the page event, and the rows' ask carries it", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  const { ctx, asked } = ctxBy((m, p) => (p === "/t/443/act" ? { ok: true, status: 200, body: { view: view({ kind: "answer", choice: "end", at: 5, stale: false }) } } : null));
  bp.mountBlueprint(ctx);
  const number = () => {
    const detail = {};
    w.document.dispatchEvent(new w.CustomEvent(bp.QUESTION_READ, { detail }));
    return detail.read;
  };
  const ask = (v, read) => {
    const detail = { n: 443, view: v, read };
    w.document.dispatchEvent(new w.CustomEvent(bp.QUESTION_ASK, { detail }));
    return detail.presses;
  };
  const row = w.document.getElementById("obeya-presses");
  const first = number();
  assert.ok(Number.isInteger(first) && first > 0);
  row.replaceChildren(...ask(view(), first));
  const slow = number();
  pressOf(row, "End this planning session").click();
  await tick(30);
  row.replaceChildren(...ask(view(), slow));
  assert.deepEqual(shown(row)[1], [bp.SENT, true], "a read numbered below the floor");
  row.replaceChildren(...ask(view()));
  assert.deepEqual(shown(row)[1], [bp.SENT, true], "a read with no number");
  row.replaceChildren(...ask(view({ kind: "answer", choice: "end", at: 5, stale: false }), number()));
  assert.deepEqual(shown(row)[1], [bp.SENT, true], "a later read that shows it waits");
  row.replaceChildren(...ask(view({ kind: "reply", choice: null, at: 6, stale: false }), number()));
  assert.deepEqual(shown(row).slice(1), [["End this planning session", false], [bp.SENT, true]], "a later read where another press waits");
  assert.equal(acts(asked).length, 1);
  clean(bp);
});

test("the annex's refusal that a press is sent already is shown as sent, never as a failure", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  const already = { ok: false, status: 409, body: { error: "That is sent already. The factory acts on it at its next look. The answer “End this planning session” is sent." } };
  const { ctx, asked, toasts } = ctxBy((m, p) => (p === "/t/443/act" ? already : null));
  bp.mountBlueprint(ctx);
  const row = w.document.getElementById("obeya-presses");
  row.replaceChildren(...bp.questionPresses(ctx, 443, view(), numberOf(bp, ctx)));
  pressOf(row, "End this planning session").click();
  await tick(30);
  assert.deepEqual(shown(row)[1], [bp.SENT, true], "it reads as sent and is off");
  assert.deepEqual(toasts, [], "no failure is said");
  row.replaceChildren(...bp.questionPresses(ctx, 443, view(), 0));
  assert.deepEqual(shown(row)[1], [bp.SENT, true], "and a drawing from a read with no number does not draw it on");
  // A reply the annex says is sent already: the form stays open with the
  // words, and says the annex's words and that they were not sent.
  const dlg = w.document.getElementById("obeya-confirm");
  const f = await reply(bp, ctx, "again");
  assert.equal(f.querySelector(".obeya-reply-said").textContent, already.body.error + " " + bp.REPLY_NOT_SENT);
  assert.ok(dlg.open, "the form stays open");
  assert.equal(f.querySelector("textarea").value, "again", "with the words");
  assert.deepEqual(toasts, []);
  assert.equal(acts(asked).length, 2);
  clean(bp);
});
