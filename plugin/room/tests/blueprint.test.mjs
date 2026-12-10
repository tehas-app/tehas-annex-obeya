// The blueprint's question: its presses from the ticket's view (the one
// that waits reads as sent and is off, the other stays on, a stale one is
// said and on again), the reply's words asked for first and refused in
// the form, each press sent once, the status line's chip, and the part's
// listener and late answers ended with it. The window is the oracle's
// jsdom, installed with the oracle (npm ci --ignore-scripts in
// prototype/oracle). Under CI a missing jsdom fails these tests; on a
// checkout of one's own without the oracle they say so and stay aside.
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
<div id="obeya-stream"></div><div id="obeya-thinking" hidden>One moment</div><div id="obeya-presses"></div>
<dialog id="obeya-confirm"></dialog><dialog id="obeya-sheet"></dialog></body></html>`;

let w = null;
function win() {
  if (!w) {
    w = new JSDOM(PAGE, { url: "http://127.0.0.1:9/app/t/443", pretendToBeVisual: true }).window;
    for (const k of ["window", "document", "Node", "Element", "HTMLElement", "DocumentFragment", "Text", "Comment", "SVGElement", "MutationObserver", "Event", "MouseEvent"]) globalThis[k] = w[k] ?? w;
    // jsdom's dialog has no modal of its own: open and close are enough here.
    const D = w.HTMLDialogElement.prototype;
    if (typeof D.showModal !== "function") D.showModal = function () { this.setAttribute("open", ""); };
    if (typeof D.close !== "function") D.close = function () { this.removeAttribute("open"); this.dispatchEvent(new w.Event("close")); };
  }
  return w;
}
// The view's modules read the window as they load, so even the pure parts are loaded under it.
const mod = (name) => {
  win();
  return import(new URL("../dist/view/" + name, import.meta.url).href);
};
const tick = (ms = 10) => new Promise((r) => setTimeout(r, ms));

const QUESTION = { answers: [{ label: "Update this issue", choice: "update" }, { label: "End this planning session", choice: "end" }], why: null };
const ACTIONS = [{ kind: "hold", text: "Hold", enabled: true }, { kind: "reply", text: "Reply to the planner", enabled: true, why: null }];
const view = (pending = null) => ({ issue: 443, question: QUESTION, actions: ACTIONS, pending });

// ---- Pure ----

test("the question's presses: each answer by its label and the reply, the one that waits sent and off", async (t) => {
  if (!windowOr(t)) return;
  const { questionOf, SENT } = await mod("blueprint.js");
  const open = questionOf(view());
  assert.deepEqual(open.presses.map((p) => [p.kind, p.label, p.enabled]), [["answer", "Update this issue", true], ["answer", "End this planning session", true], ["reply", "Reply to the planner", true]]);
  assert.equal(open.stale, null);
  const sent = questionOf(view({ kind: "answer", choice: "end", stale: false }));
  assert.deepEqual(sent.presses.map((p) => [p.label, p.choice, p.sent, p.enabled]), [["Update this issue", "Update this issue", false, true], [SENT, "End this planning session", true, false], ["Reply to the planner", "", false, true]]);
  const replied = questionOf(view({ kind: "reply", choice: null, stale: false }));
  assert.deepEqual(replied.presses.map((p) => p.label), ["Update this issue", "End this planning session", SENT]);
  assert.equal(replied.presses[2].enabled, false);
});

test("a press the factory has not acted on for long is said, and on again", async (t) => {
  if (!windowOr(t)) return;
  const { questionOf } = await mod("blueprint.js");
  const r = questionOf(view({ kind: "reply", choice: null, stale: true }));
  assert.equal(r.stale, "The factory has not acted on your reply to the planner yet. It can be sent again.");
  assert.ok(r.presses.every((p) => p.enabled));
  const a = questionOf(view({ kind: "answer", choice: "update", stale: true }));
  assert.equal(a.stale, "The factory has not acted on the answer “Update this issue” yet. It can be sent again.");
});

test("a view with no question gives no presses, and the question's own why turns its answers off", async (t) => {
  if (!windowOr(t)) return;
  const { questionOf } = await mod("blueprint.js");
  for (const v of [null, "x", {}, { actions: [{ kind: "hold" }] }]) assert.equal(questionOf(v), null);
  const off = questionOf({ question: { answers: QUESTION.answers, why: "The question is closed." }, actions: [] });
  assert.deepEqual(off.presses.map((p) => [p.enabled, p.why]), [[false, "The question is closed."], [false, "The question is closed."]]);
  const bad = questionOf({ question: { answers: [{ label: 3 }, null, { label: "Fine", choice: "update" }] } });
  assert.deepEqual(bad.presses.map((p) => p.label), ["Fine"]);
});

test("a reply longer than the annex takes is refused in its own words", async (t) => {
  if (!windowOr(t)) return;
  const { replyRefused, REPLY_LENGTH } = await mod("blueprint.js");
  assert.equal(REPLY_LENGTH, "A reply to the planner is 1 to 4000 characters.");
  assert.equal(replyRefused("x".repeat(4000)), null);
  assert.equal(replyRefused("x".repeat(4001)), REPLY_LENGTH);
});

test("a status line names both stages as the annex names them, and the factory's own words", async (t) => {
  if (!windowOr(t)) return;
  const { statusOf } = await mod("blueprint.js");
  assert.deepEqual(statusOf({ from: "ask", to: "plan", fromName: "Waits on you", toName: "Blueprint", says: "Drawing the blueprint" }), { cls: "obeya-change obeya-s-plan", from: "Waits on you", to: "Blueprint", says: "Drawing the blueprint" });
  assert.deepEqual(statusOf({ from: "queue", to: "build" }), { cls: "obeya-change obeya-s-build", from: "In line", to: "Production", says: null });
  assert.equal(statusOf({ from: "queue" }), null);
  assert.equal(statusOf("plan"), null);
});

// ---- The window ----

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

test("an answer is sent once by its label, and the presses are drawn anew from the view the annex answers with", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  let answer = null;
  const { ctx, asked } = ctxBy((m, p) => (p === "/t/443/act" ? new Promise((r) => (answer = r)) : null));
  bp.mountBlueprint(ctx);
  const row = w.document.getElementById("obeya-presses");
  row.replaceChildren(...bp.questionPresses(ctx, 443, view()));
  const end = [...row.children].find((b) => b.textContent === "End this planning session");
  end.click();
  end.click();
  await tick();
  assert.equal(asked.filter(([, p]) => p === "/t/443/act").length, 1, "sent once");
  assert.deepEqual(asked[0], ["POST", "/t/443/act", { kind: "answer", choice: "End this planning session" }]);
  assert.ok(end.disabled && end.getAttribute("aria-busy") === "true", "busy until the annex answers");
  let sent = 0;
  w.document.addEventListener(bp.QUESTION_SENT, () => sent++);
  answer({ ok: true, status: 200, body: { said: "@alice answered End this planning session on #443", view: view({ kind: "answer", choice: "end", stale: false }) } });
  await tick(50);
  assert.deepEqual([...row.children].map((b) => [b.textContent, b.disabled]), [["Update this issue", false], [bp.SENT, true], ["Reply to the planner", false]]);
  assert.equal(sent, 1, "the rows are told to read the ticket again");
  bp.unmountBlueprint();
});

test("a refused answer says why and may be pressed again", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  const { ctx, toasts } = ctxBy((m, p) => (p === "/t/443/act" ? { ok: false, status: 409, body: { error: "That answer is not one the question offers now." } } : null));
  bp.mountBlueprint(ctx);
  const [upd] = bp.questionPresses(ctx, 443, view());
  w.document.getElementById("obeya-presses").replaceChildren(upd);
  upd.click();
  await tick(30);
  assert.deepEqual(toasts, ["That answer is not one the question offers now."]);
  assert.ok(!upd.disabled && !upd.hasAttribute("aria-busy"));
  bp.unmountBlueprint();
});

test("Reply to the planner asks for the words first, refuses too many in the form, and sends them once pressed", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  const { ctx, asked } = ctxBy((m, p, body) => (p === "/t/443/act" ? (body.text.length > 4000 ? { ok: false, status: 400, body: { error: "A reply to the planner is 1 to 4000 characters." } } : { ok: true, status: 200, body: { said: "ok" } }) : null));
  bp.mountBlueprint(ctx);
  const dlg = w.document.getElementById("obeya-confirm");
  const reply = bp.questionPresses(ctx, 443, view()).find((b) => b.textContent === "Reply to the planner");
  reply.click();
  const form = dlg.querySelector("form.obeya-reply-form");
  const area = form.querySelector("textarea");
  assert.ok(dlg.open && area.required && area.minLength === 1 && area.maxLength === 4000);
  assert.equal(form.querySelector("h2").textContent, "Reply to the planner on #443");
  assert.equal(w.document.activeElement, area);
  assert.equal(asked.length, 0, "nothing is sent before the press");
  [...form.querySelectorAll("button")].find((b) => b.textContent === "Keep it").click();
  assert.ok(!dlg.open, "Keep it closes the form");
  assert.equal(asked.length, 0, "and sends nothing");
  reply.click();
  const f2 = dlg.querySelector("form.obeya-reply-form");
  const words = f2.querySelector("textarea");
  const go = [...f2.querySelectorAll("button[type=submit]")][0];
  words.value = "<b>Show</b> nothing. " + "x".repeat(4000);
  f2.dispatchEvent(new w.Event("submit", { cancelable: true }));
  await tick(20);
  assert.equal(f2.querySelector(".obeya-reply-said").textContent, "A reply to the planner is 1 to 4000 characters.");
  assert.ok(dlg.open && words.value.startsWith("<b>Show</b>"), "the form stays open with the words");
  assert.ok(!go.disabled && go.textContent === "Send the reply");
  assert.equal(asked.length, 0, "too many words are not sent");
  words.value = "  Show nothing for the factory.  ";
  f2.dispatchEvent(new w.Event("submit", { cancelable: true }));
  f2.dispatchEvent(new w.Event("submit", { cancelable: true }));
  await tick(30);
  assert.deepEqual(asked.filter(([, p]) => p === "/t/443/act").map(([, , b]) => b), [{ kind: "reply", text: "Show nothing for the factory." }], "sent once, trimmed");
  assert.ok(!dlg.open, "the form closes once the annex takes it");
  bp.unmountBlueprint();
});

test("the rows' ask is answered while the part is mounted, and an answer that comes after it ended touches nothing", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  let answer = null;
  const { ctx } = ctxBy((m, p) => (p === "/t/443/act" ? new Promise((r) => (answer = r)) : null));
  bp.mountBlueprint(ctx);
  const ask = () => {
    const e = new w.CustomEvent(bp.QUESTION_ASK, { detail: { n: 443, view: view(), presses: null } });
    w.document.dispatchEvent(e);
    return e.detail.presses;
  };
  const presses = ask();
  assert.deepEqual(presses.map((b) => b.textContent), ["Update this issue", "End this planning session", "Reply to the planner"]);
  const sheet = w.document.getElementById("obeya-sheet");
  sheet.showModal();
  presses[0].click();
  await tick();
  bp.unmountBlueprint();
  assert.equal(ask(), null, "no answer once ended");
  let sent = 0;
  w.document.addEventListener(bp.QUESTION_SENT, () => sent++);
  answer({ ok: true, status: 200, body: { view: view({ kind: "answer", choice: "update", stale: false }) } });
  await tick(30);
  assert.equal(sent, 0, "no word to the rows after the end");
  assert.ok(sheet.open, "the ticket view is left as it is");
  sheet.close();
});

test("a status line in the chat shows its chip before its text, and one that does not read is its text", async (t) => {
  if (!windowOr(t)) return;
  const chat = await mod("chat.js");
  const bp = await mod("blueprint.js");
  const CHAT = { cid: "vx7fq9nw4", helper: "Mustikka", title: "Ticket page shows who asked", kind: "ticket", ticket: 443, version: 3 };
  const lines = [
    { seq: 4, at: 1, who: "status", text: "Your answer started a new turn. <b>#443</b>", status: { n: 443, from: "ask", to: "plan", fromName: "Waits on you", toName: "Blueprint", says: "Drawing the blueprint" } },
    { seq: 5, at: 1, who: "status", text: "Moved on.", status: { to: 7 } },
  ];
  const { ctx } = ctxBy((m, p) => (p === "/t/443" || p === "/chats/" + CHAT.cid ? { ok: true, status: 200, body: { chat: CHAT, lines, busy: false } } : null));
  chat.mountChat(ctx);
  bp.mountBlueprint(ctx);
  let chip = null;
  for (let i = 0; i < 200 && !chip; i++) {
    await tick();
    chip = w.document.querySelector('[data-obeya-seq="4"].obeya-say.obeya-bot .obeya-change');
  }
  assert.ok(chip, "the chip is drawn in the helper's turn");
  assert.match(chip.textContent.trim(), /^Waits on you\s*→ Blueprint/);
  assert.equal(chip.querySelector(".obeya-says").textContent, "Drawing the blueprint");
  const msg = chip.closest(".obeya-msg");
  assert.equal(msg.firstElementChild.firstElementChild, chip, "the chip comes first");
  assert.equal(msg.querySelectorAll("b").length, 0, "the annex's text is never markup");
  const plain = w.document.querySelector('[data-obeya-seq="5"]');
  assert.ok(plain && !plain.querySelector(".obeya-change") && plain.textContent.includes("Moved on."));
  bp.unmountBlueprint();
});

test("an answer that comes after the part ended changes nothing on the page, refused or taken", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  const answers = [];
  const { ctx, toasts } = ctxBy((m, p) => (p === "/t/443/act" ? new Promise((r) => answers.push(r)) : null));
  bp.mountBlueprint(ctx);
  const row = w.document.getElementById("obeya-presses");
  row.replaceChildren(...bp.questionPresses(ctx, 443, view()));
  const [upd] = [...row.children];
  upd.click();
  await tick();
  // The reply form, sent while the part is still there.
  const dlg = w.document.getElementById("obeya-confirm");
  bp.askReply(ctx, 443);
  const form = dlg.querySelector("form.obeya-reply-form");
  form.querySelector("textarea").value = "Per account, please.";
  form.dispatchEvent(new w.Event("submit", { cancelable: true }));
  await tick();
  const before = [...row.children].map((b) => [b.textContent, b.disabled]);
  bp.unmountBlueprint();
  answers[0]({ ok: true, status: 200, body: { view: view({ kind: "answer", choice: "update", stale: false }) } });
  await tick(30);
  // The reply waited for the answer; the part is gone, so it is never sent.
  for (const r of answers.slice(1)) r({ ok: false, status: 409, body: { error: "refused late" } });
  await tick(30);
  assert.deepEqual([...row.children].map((b) => [b.textContent, b.disabled]), before, "the row is not drawn anew");
  assert.deepEqual(toasts, [], "nothing is said");
  assert.equal(form.querySelector(".obeya-reply-said").textContent, "", "the form says nothing");
  assert.ok(!dlg.open && !form.isConnected, "the reply form ended with the part");
  row.replaceChildren();
});

test("a late refusal after the part ended neither says it nor turns the press on", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  let answer = null;
  const { ctx, toasts } = ctxBy((m, p) => (p === "/t/443/act" ? new Promise((r) => (answer = r)) : null));
  bp.mountBlueprint(ctx);
  const row = w.document.getElementById("obeya-presses");
  row.replaceChildren(...bp.questionPresses(ctx, 443, view()));
  const [upd] = [...row.children];
  upd.click();
  await tick();
  bp.unmountBlueprint();
  answer({ ok: false, status: 409, body: { error: "refused late" } });
  await tick(30);
  assert.deepEqual(toasts, []);
  assert.ok(upd.disabled, "the press is left as it was");
  row.replaceChildren();
});

test("a second press on a ticket waits for the first and is then sent, never dropped without a word", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  const answers = [];
  const { ctx, asked, toasts } = ctxBy((m, p) => (p === "/t/443/act" ? new Promise((r) => answers.push(r)) : null));
  bp.mountBlueprint(ctx);
  const row = w.document.getElementById("obeya-presses");
  row.replaceChildren(...bp.questionPresses(ctx, 443, view()));
  const [upd, end] = [...row.children];
  upd.click();
  await tick();
  end.click();
  await tick();
  assert.equal(asked.length, 1, "the second waits for the first");
  assert.ok(end.disabled && end.getAttribute("aria-busy") === "true", "and reads busy while it waits");
  answers[0]({ ok: false, status: 409, body: { error: "The factory is busy." } });
  await tick(30);
  assert.deepEqual(asked.map(([, , b]) => b), [{ kind: "answer", choice: "Update this issue" }, { kind: "answer", choice: "End this planning session" }]);
  answers[1]({ ok: true, status: 200, body: { view: view({ kind: "answer", choice: "end", stale: false }) } });
  await tick(50);
  assert.deepEqual(toasts, ["The factory is busy."]);
  assert.deepEqual([...row.children].map((b) => [b.textContent, b.disabled]), [["Update this issue", false], [bp.SENT, true], ["Reply to the planner", false]], "the second press's answer draws the row");
  bp.unmountBlueprint();
  row.replaceChildren();
});

test("a reply sent while an answer is on its way is sent after it, and its press reads as sent once taken", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  const answers = [];
  const { ctx, asked } = ctxBy((m, p) => (p === "/t/443/act" ? new Promise((r) => answers.push(r)) : null));
  bp.mountBlueprint(ctx);
  const row = w.document.getElementById("obeya-presses");
  row.replaceChildren(...bp.questionPresses(ctx, 443, view()));
  const [upd, , reply] = [...row.children];
  upd.click();
  await tick();
  reply.click();
  const dlg = w.document.getElementById("obeya-confirm");
  const form = dlg.querySelector("form.obeya-reply-form");
  form.querySelector("textarea").value = "Per account, please.";
  form.dispatchEvent(new w.Event("submit", { cancelable: true }));
  await tick();
  answers[0]({ ok: false, status: 409, body: { error: "The factory is busy." } });
  await tick(30);
  assert.deepEqual(asked.map(([, , b]) => b)[1], { kind: "reply", text: "Per account, please." });
  answers[1]({ ok: true, status: 200, body: { said: "ok" } });
  await tick(50);
  assert.ok(!dlg.open, "the form closes once taken");
  assert.ok(reply.disabled && reply.textContent === bp.SENT, "the reply's press is off and reads as sent");
  bp.unmountBlueprint();
  row.replaceChildren();
});

test("a reply is measured in characters as the annex counts them", async (t) => {
  if (!windowOr(t)) return;
  const { replyRefused, REPLY_LENGTH } = await mod("blueprint.js");
  assert.equal(replyRefused("\u{1F44D}".repeat(4000)), null);
  assert.equal(replyRefused("\u{1F44D}".repeat(4001)), REPLY_LENGTH);
});

test("a status line naming no stage of the prototype's is drawn as its text, whatever the names", async (t) => {
  if (!windowOr(t)) return;
  const { statusOf, statusChip } = await mod("blueprint.js");
  const s = statusOf({ from: "constructor", to: "toString" });
  assert.deepEqual(s, { cls: "obeya-change", from: "constructor", to: "toString", says: null });
  assert.equal(statusChip(s).textContent, "constructor→ toString");
});

test("a press drawn by a part that ended answers into nothing even once the part is mounted again", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  const answers = [];
  const { ctx, asked, toasts } = ctxBy((m, p) => (p === "/t/443/act" ? new Promise((r) => answers.push(r)) : null));
  bp.mountBlueprint(ctx);
  const row = w.document.getElementById("obeya-presses");
  row.replaceChildren(...bp.questionPresses(ctx, 443, view()));
  const [upd, end] = [...row.children];
  upd.click();
  await tick();
  bp.mountBlueprint(ctx);
  const before = [...row.children].map((b) => [b.textContent, b.disabled, b.getAttribute("aria-busy")]);
  answers[0]({ ok: false, status: 409, body: { error: "refused late" } });
  await tick(30);
  assert.deepEqual(toasts, [], "the refusal is not said by the part mounted since");
  assert.deepEqual([...row.children].map((b) => [b.textContent, b.disabled, b.getAttribute("aria-busy")]), before, "the old presses are left as they were");
  end.click();
  await tick();
  assert.equal(asked.length, 1, "a press of the ended part sends nothing");
  // The presses the part mounted now draws answer as before.
  row.replaceChildren(...bp.questionPresses(ctx, 443, view()));
  row.children[1].click();
  await tick();
  assert.equal(asked.length, 2);
  answers[1]({ ok: true, status: 200, body: { view: view({ kind: "answer", choice: "end", stale: false }) } });
  await tick(50);
  assert.deepEqual([...row.children].map((b) => b.textContent), ["Update this issue", bp.SENT, "Reply to the planner"]);
  bp.unmountBlueprint();
  row.replaceChildren();
});

test("the reply form ends with the part: closed, and a press on it after sends nothing and changes nothing", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  const { ctx, asked, toasts } = ctxBy((m, p) => (p === "/t/443/act" ? { ok: false, status: 409, body: { error: "refused late" } } : null));
  bp.mountBlueprint(ctx);
  const dlg = w.document.getElementById("obeya-confirm");
  const reply = bp.questionPresses(ctx, 443, view()).find((b) => b.textContent === "Reply to the planner");
  reply.click();
  const form = dlg.querySelector("form.obeya-reply-form");
  const go = form.querySelector("button[type=submit]");
  form.querySelector("textarea").value = "Per account, please.";
  bp.unmountBlueprint();
  assert.ok(!dlg.open, "the dialog the part opened is closed with it");
  assert.equal(dlg.querySelector("form.obeya-reply-form"), null, "and its form is gone");
  form.dispatchEvent(new w.Event("submit", { cancelable: true }));
  await tick(30);
  assert.equal(asked.length, 0, "nothing is sent");
  assert.deepEqual(toasts, []);
  assert.ok(!go.disabled && go.textContent === "Send the reply" && !go.hasAttribute("aria-busy"), "the form is not marked busy");
  assert.equal(bp.askReply(ctx, 443), null, "no form is opened while the part is not mounted");
  assert.ok(!dlg.open);
  // A form another part put in the dialog is not closed by this part's end.
  bp.mountBlueprint(ctx);
  bp.questionPresses(ctx, 443, view()).find((b) => b.textContent === "Reply to the planner").click();
  const other = w.document.createElement("form");
  dlg.replaceChildren(other);
  bp.unmountBlueprint();
  assert.ok(dlg.open && other.isConnected, "another part's form stays");
  dlg.close();
  dlg.replaceChildren();
});

test("the reply form takes 1 to 4000 in the page, as the prototype draws it, and the annex's count decides", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  const { ctx, asked } = ctxBy((m, p) => (p === "/t/443/act" ? { ok: true, status: 200, body: { said: "ok" } } : null));
  bp.mountBlueprint(ctx);
  const f = bp.askReply(ctx, 443);
  const area = f.querySelector("textarea");
  assert.ok(area.required && area.minLength === 1 && area.maxLength === 4000, "the page's limit is the prototype's");
  const text = "\u{1F44D}".repeat(bp.REPLY_MAX);
  area.value = text;
  f.dispatchEvent(new w.Event("submit", { cancelable: true }));
  await tick(30);
  assert.equal(acts(asked).length, 1);
  assert.equal(acts(asked)[0].text, text);
  bp.unmountBlueprint();
});

test("a status line for a change ready to merge, with its preview up, links to try it", async (t) => {
  if (!windowOr(t)) return;
  const { tryOf, tryLink } = await mod("blueprint.js");
  const up = { from: "build", to: "review", try: { url: "https://pr-443.preview.test/", host: "pr-443.preview.test" } };
  assert.deepEqual(tryOf(up), { url: "https://pr-443.preview.test/", host: "pr-443.preview.test" });
  assert.equal(tryOf({ ...up, try: { url: "https://evil.example/x", host: "trusted.example" } }).host, "evil.example", "the link reads as the site it opens");
  assert.equal(tryOf({ ...up, to: "ship" }), null, "only for a change in review");
  assert.equal(tryOf({ ...up, try: { url: "javascript:alert(1)", host: "x" } }), null, "only an http or https address");
  assert.equal(tryOf({ ...up, try: { url: "not a url", host: "x" } }), null);
  assert.equal(tryOf({ from: "build", to: "review" }), null);
  const a = tryLink({ url: "https://pr-443.preview.test/", host: "<b>pr</b>" });
  assert.equal(a.textContent, "<b>pr</b>", "the host is text");
  assert.ok(a.target === "_blank" && a.rel === "noopener" && a.className === "obeya-try");
});

test("in the chat, the status line's text ends with the link to try the change", async (t) => {
  if (!windowOr(t)) return;
  const chat = await mod("chat.js");
  const bp = await mod("blueprint.js");
  const CHAT = { cid: "vx7fq9nw5", helper: "Mustikka", title: "Ticket page shows who asked", kind: "ticket", ticket: 443, version: 3 };
  const lines = [
    { seq: 6, at: 1, who: "status", text: "#443 is ready to merge. Try it: pr-443.preview.test", status: { n: 443, from: "build", to: "review", try: { url: "https://pr-443.preview.test/", host: "pr-443.preview.test" } } },
    { seq: 7, at: 1, who: "status", text: "Shipped.", status: { n: 443, from: "review", to: "ship", try: { url: "https://pr-443.preview.test/", host: "pr-443.preview.test" } } },
  ];
  const { ctx } = ctxBy((m, p) => (p === "/t/443" || p === "/chats/" + CHAT.cid ? { ok: true, status: 200, body: { chat: CHAT, lines, busy: false } } : null));
  w.document.getElementById("obeya-stream").replaceChildren();
  chat.mountChat(ctx);
  bp.mountBlueprint(ctx);
  let link = null;
  for (let i = 0; i < 200 && !link; i++) {
    await tick();
    link = w.document.querySelector('[data-obeya-seq="6"] a.obeya-try');
  }
  assert.ok(link, "the link is drawn");
  assert.equal(link.href, "https://pr-443.preview.test/");
  assert.equal(link.parentElement.textContent, "#443 is ready to merge. Try it: pr-443.preview.test", "the annex's own Try it is the link, said once");
  assert.equal(link.textContent, "pr-443.preview.test");
  assert.equal(w.document.querySelectorAll('[data-obeya-seq="6"] a.obeya-try').length, 1);
  assert.equal(w.document.querySelector('[data-obeya-seq="7"] a.obeya-try'), null, "a shipped change has none");
  bp.unmountBlueprint();
});

/** The answers the annex was asked for, by their bodies. @param {any[]} asked */
const acts = (asked) => asked.filter(([, p]) => p === "/t/443/act").map(([, , b]) => b);

test("a press drawn anew while the same press waits reads as on its way, and is sent once", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  const answers = [];
  const { ctx, asked } = ctxBy((m, p) => (p === "/t/443/act" ? new Promise((r) => answers.push(r)) : null));
  bp.mountBlueprint(ctx);
  const row = w.document.getElementById("obeya-presses");
  row.replaceChildren(...bp.questionPresses(ctx, 443, view()));
  const [upd, end] = [...row.children];
  upd.click();
  await tick();
  end.click();
  await tick();
  answers[0]({ ok: true, status: 200, body: { view: view({ kind: "answer", choice: "update", stale: false }) } });
  await tick(30);
  const end2 = [...row.children].find((b) => b.textContent === "End this planning session");
  assert.ok(end2 && end2.disabled && end2.getAttribute("aria-busy") === "true", "the End drawn anew is busy while End is on its way");
  end2.click();
  await tick();
  for (const r of answers.slice(1)) r({ ok: true, status: 200, body: { view: view({ kind: "answer", choice: "end", stale: false }) } });
  await tick(30);
  for (const r of answers.slice(2)) r({ ok: true, status: 200, body: { view: view({ kind: "answer", choice: "end", stale: false }) } });
  await tick(30);
  assert.equal(acts(asked).filter((b) => b.choice === "End this planning session").length, 1, "End sent once");
  assert.deepEqual([...row.children].map((b) => [b.textContent, b.disabled]), [["Update this issue", false], [bp.SENT, true], ["Reply to the planner", false]]);
  bp.unmountBlueprint();
  row.replaceChildren();
});

test("the same answer pressed in the row and in the ticket view's pin is sent once", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  const answers = [];
  const { ctx, asked } = ctxBy((m, p) => (p === "/t/443/act" ? new Promise((r) => answers.push(r)) : null));
  bp.mountBlueprint(ctx);
  const row = w.document.getElementById("obeya-presses");
  const pin = w.document.createElement("div");
  w.document.getElementById("obeya-sheet").append(pin);
  row.replaceChildren(...bp.questionPresses(ctx, 443, view()));
  pin.replaceChildren(...bp.questionPresses(ctx, 443, view()));
  const endA = row.children[1];
  const endB = pin.children[1];
  endA.click();
  await tick();
  endB.click();
  await tick();
  assert.ok(endB.disabled && endB.getAttribute("aria-busy") === "true", "the pin's End is busy while the row's is on its way");
  answers[0]({ ok: true, status: 200, body: { view: view({ kind: "answer", choice: "end", stale: false }) } });
  await tick(30);
  for (const r of answers.slice(1)) r({ ok: true, status: 200, body: { view: view({ kind: "answer", choice: "end", stale: false }) } });
  await tick(30);
  assert.equal(acts(asked).length, 1, "sent once");
  assert.deepEqual([...pin.children].map((b) => [b.textContent, b.disabled]), [["Update this issue", false], [bp.SENT, true], ["Reply to the planner", false]], "the pin is drawn from the answer too");
  bp.unmountBlueprint();
  row.replaceChildren();
  pin.remove();
});

test("while a reply is on its way, Keep it is off, and a refusal after the form was closed is still said", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  const answers = [];
  const { ctx, asked, toasts } = ctxBy((m, p) => (p === "/t/443/act" ? new Promise((r) => answers.push(r)) : null));
  bp.mountBlueprint(ctx);
  const dlg = w.document.getElementById("obeya-confirm");
  const f = bp.askReply(ctx, 443);
  f.querySelector("textarea").value = "Per account, please.";
  f.dispatchEvent(new w.Event("submit", { cancelable: true }));
  await tick();
  const keep = [...f.querySelectorAll("button")].find((b) => b.textContent === "Keep it");
  assert.ok(keep.disabled, "Keep it is off while the reply is on its way");
  const esc = new w.Event("cancel", { cancelable: true });
  dlg.dispatchEvent(esc);
  assert.ok(esc.defaultPrevented, "Esc does not close the form while the reply is on its way");
  // Another part closes the dialog all the same.
  dlg.close();
  answers[0]({ ok: false, status: 409, body: { error: "The planner has moved on." } });
  await tick(30);
  assert.deepEqual(toasts, ["The planner has moved on."], "the refusal is said where the person sees it");
  assert.equal(acts(asked).length, 1);
  bp.unmountBlueprint();
});

test("a second reply while one is on its way is not sent, and says so in its form", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  const answers = [];
  const { ctx, asked } = ctxBy((m, p) => (p === "/t/443/act" ? new Promise((r) => answers.push(r)) : null));
  bp.mountBlueprint(ctx);
  const dlg = w.document.getElementById("obeya-confirm");
  const f1 = bp.askReply(ctx, 443);
  f1.querySelector("textarea").value = "Per account.";
  f1.dispatchEvent(new w.Event("submit", { cancelable: true }));
  await tick();
  dlg.close();
  const f2 = bp.askReply(ctx, 443);
  f2.querySelector("textarea").value = "Per account.";
  f2.dispatchEvent(new w.Event("submit", { cancelable: true }));
  await tick();
  assert.equal(f2.querySelector(".obeya-reply-said").textContent, bp.REPLY_ON_ITS_WAY);
  for (const r of answers) r({ ok: true, status: 200, body: { said: "ok" } });
  await tick(30);
  for (const r of answers.slice(1)) r({ ok: true, status: 200, body: { said: "ok" } });
  await tick(30);
  assert.deepEqual(acts(asked), [{ kind: "reply", text: "Per account." }], "sent once");
  bp.unmountBlueprint();
  if (dlg.open) dlg.close();
  dlg.replaceChildren();
});

// ---- One answer per question, whatever drawing presses it ----

/** The press of a drawing by its label. @param {ParentNode} where @param {string} label */
const pressOf = (where, label) => [...where.children].find((b) => b.textContent === label);
/** A drawing's presses as [text, off]. @param {ParentNode} where */
const shown = (where) => [...where.children].map((b) => [b.textContent, b.disabled]);
const TAKEN_END = { ok: true, status: 200, body: { view: view({ kind: "answer", choice: "end", stale: false }) } };

/** The row and the ticket view's pin, each drawn from the view read before any press. */
function rowAndPin(bp, ctx) {
  const row = w.document.getElementById("obeya-presses");
  const pin = w.document.createElement("div");
  w.document.getElementById("obeya-sheet").append(pin);
  row.replaceChildren(...bp.questionPresses(ctx, 443, view()));
  pin.replaceChildren(...bp.questionPresses(ctx, 443, view()));
  return { row, pin, done: () => (row.replaceChildren(), pin.remove()) };
}

test("an answer taken from the row is not sent again from the pin drawn before it", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  const answers = [];
  const { ctx, asked } = ctxBy((m, p) => (p === "/t/443/act" ? new Promise((r) => answers.push(r)) : null));
  bp.mountBlueprint(ctx);
  const { row, pin, done } = rowAndPin(bp, ctx);
  const endPin = pressOf(pin, "End this planning session");
  pressOf(row, "End this planning session").click();
  await tick();
  answers[0](TAKEN_END);
  await tick(30);
  assert.deepEqual(shown(pin), [["Update this issue", false], [bp.SENT, true], ["Reply to the planner", false]], "the pin is drawn from the answer");
  // Turned on again by someone else all the same: the press is still not sent.
  endPin.disabled = false;
  endPin.click();
  await tick(30);
  for (const r of answers.slice(1)) r(TAKEN_END);
  await tick(30);
  assert.equal(acts(asked).length, 1, "End sent once");
  bp.unmountBlueprint();
  done();
});

test("an answer taken from the pin is not sent again from the row drawn before it", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  const answers = [];
  const { ctx, asked } = ctxBy((m, p) => (p === "/t/443/act" ? new Promise((r) => answers.push(r)) : null));
  bp.mountBlueprint(ctx);
  const { row, pin, done } = rowAndPin(bp, ctx);
  w.document.getElementById("obeya-sheet").showModal();
  const endRow = pressOf(row, "End this planning session");
  pressOf(pin, "End this planning session").click();
  await tick();
  answers[0](TAKEN_END);
  await tick(30);
  assert.ok(!w.document.getElementById("obeya-sheet").open, "the ticket view closes once taken");
  assert.deepEqual(shown(row), [["Update this issue", false], [bp.SENT, true], ["Reply to the planner", false]], "the row left on show is drawn from the answer");
  endRow.disabled = false;
  endRow.click();
  await tick(30);
  for (const r of answers.slice(1)) r(TAKEN_END);
  await tick(30);
  assert.equal(acts(asked).length, 1, "End sent once");
  bp.unmountBlueprint();
  done();
});

test("a drawing made after an answer was taken, from a view read before it, shows it sent and does not send it", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  const answers = [];
  const { ctx, asked } = ctxBy((m, p) => (p === "/t/443/act" ? new Promise((r) => answers.push(r)) : null));
  bp.mountBlueprint(ctx);
  const row = w.document.getElementById("obeya-presses");
  row.replaceChildren(...bp.questionPresses(ctx, 443, view()));
  pressOf(row, "End this planning session").click();
  await tick();
  answers[0]({ ok: true, status: 200, body: { said: "ok" } });
  await tick(30);
  const late = w.document.createElement("div");
  late.replaceChildren(...bp.questionPresses(ctx, 443, view()));
  assert.deepEqual(shown(late), [["Update this issue", false], [bp.SENT, true], ["Reply to the planner", false]]);
  const end = late.children[1];
  end.disabled = false;
  end.click();
  await tick(30);
  for (const r of answers.slice(1)) r(TAKEN_END);
  await tick(30);
  assert.equal(acts(asked).length, 1, "End sent once");
  bp.unmountBlueprint();
  row.replaceChildren();
});

test("a press that waited in the queue and was taken is not sent again from any drawing", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  const answers = [];
  const { ctx, asked } = ctxBy((m, p) => (p === "/t/443/act" ? new Promise((r) => answers.push(r)) : null));
  bp.mountBlueprint(ctx);
  const { row, pin, done } = rowAndPin(bp, ctx);
  const endPin = pressOf(pin, "End this planning session");
  pressOf(row, "Update this issue").click();
  await tick();
  pressOf(row, "End this planning session").click();
  await tick();
  answers[0]({ ok: true, status: 200, body: { view: view({ kind: "answer", choice: "update", stale: false }) } });
  await tick(30);
  answers[1](TAKEN_END);
  await tick(30);
  assert.deepEqual(shown(pin), [["Update this issue", false], [bp.SENT, true], ["Reply to the planner", false]]);
  endPin.disabled = false;
  endPin.click();
  await tick(30);
  for (const r of answers.slice(2)) r(TAKEN_END);
  await tick(30);
  assert.deepEqual(acts(asked).map((b) => b.choice), ["Update this issue", "End this planning session"], "each sent once");
  // The other answer still replaces it, as the annex lets it.
  pressOf(row, "Update this issue").click();
  await tick();
  assert.equal(acts(asked).length, 3);
  for (const r of answers.slice(2)) r({ ok: true, status: 200, body: { view: view({ kind: "answer", choice: "update", stale: false }) } });
  await tick(30);
  bp.unmountBlueprint();
  done();
});

test("a reply taken is not asked for or sent again from a drawing made before it", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  const { ctx, asked } = ctxBy((m, p) => (p === "/t/443/act" ? { ok: true, status: 200, body: { said: "ok" } } : null));
  bp.mountBlueprint(ctx);
  const dlg = w.document.getElementById("obeya-confirm");
  const { row, pin, done } = rowAndPin(bp, ctx);
  const replyPin = pressOf(pin, "Reply to the planner");
  pressOf(row, "Reply to the planner").click();
  const f = dlg.querySelector("form.obeya-reply-form");
  f.querySelector("textarea").value = "Per account.";
  f.dispatchEvent(new w.Event("submit", { cancelable: true }));
  await tick(30);
  assert.ok(!dlg.open);
  assert.ok(replyPin.disabled && replyPin.textContent === bp.SENT, "the pin's reply reads as sent");
  replyPin.disabled = false;
  replyPin.click();
  assert.ok(!dlg.open, "no form is asked for again");
  const f2 = bp.askReply(ctx, 443);
  f2.querySelector("textarea").value = "Per account.";
  f2.dispatchEvent(new w.Event("submit", { cancelable: true }));
  await tick(30);
  assert.equal(f2.querySelector(".obeya-reply-said").textContent, bp.REPLY_WAITS);
  assert.equal(acts(asked).length, 1, "sent once");
  bp.unmountBlueprint();
  done();
});

test("a taken answer the factory has not acted on for long may be sent again", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  const { ctx, asked } = ctxBy((m, p) => (p === "/t/443/act" ? TAKEN_END : null));
  bp.mountBlueprint(ctx);
  const row = w.document.getElementById("obeya-presses");
  row.replaceChildren(...bp.questionPresses(ctx, 443, view()));
  pressOf(row, "End this planning session").click();
  await tick(30);
  row.replaceChildren(...bp.questionPresses(ctx, 443, view({ kind: "answer", choice: "end", stale: true }), bp.ticketRead(ctx)));
  const end = pressOf(row, "End this planning session");
  assert.ok(end && !end.disabled, "on again, as the annex says");
  end.click();
  await tick(30);
  assert.equal(acts(asked).length, 2);
  bp.unmountBlueprint();
  row.replaceChildren();
});

test("a view read before an answer was sent again, saying it waited long, does not free it", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  const old = view({ kind: "answer", choice: "end", stale: true, at: 1 });
  const { ctx, asked } = ctxBy((m, p) => (p === "/t/443/act" ? { ok: true, status: 200, body: { view: view({ kind: "answer", choice: "end", stale: false, at: 2 }) } } : null));
  bp.mountBlueprint(ctx);
  const row = w.document.getElementById("obeya-presses");
  const read = bp.ticketRead(ctx);
  row.replaceChildren(...bp.questionPresses(ctx, 443, old, read));
  pressOf(row, "End this planning session").click();
  await tick(30);
  assert.equal(acts(asked).length, 1, "sent again, as the annex let it");
  const late = w.document.createElement("div");
  late.replaceChildren(...bp.questionPresses(ctx, 443, old, read));
  const end = pressOf(late, bp.SENT);
  assert.ok(end && end.disabled, "the old view's word does not turn it on");
  // Once a read after the answer says the press sent again waited long, it is on again.
  row.replaceChildren(...bp.questionPresses(ctx, 443, view({ kind: "answer", choice: "end", stale: true, at: 2 }), bp.ticketRead(ctx)));
  assert.ok(!pressOf(row, "End this planning session").disabled);
  bp.unmountBlueprint();
  row.replaceChildren();
});

test("a press joined across a remount says its refusal", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  const answers = [];
  const { ctx, toasts } = ctxBy((m, p) => (p === "/t/443/act" ? new Promise((r) => answers.push(r)) : null));
  bp.mountBlueprint(ctx);
  const row = w.document.getElementById("obeya-presses");
  row.replaceChildren(...bp.questionPresses(ctx, 443, view()));
  row.children[1].click();
  await tick();
  bp.unmountBlueprint();
  bp.mountBlueprint(ctx);
  row.replaceChildren(...bp.questionPresses(ctx, 443, view()));
  assert.ok(row.children[1].disabled, "busy while on its way");
  answers[0]({ ok: false, status: 409, body: { error: "The planner has moved on." } });
  await tick(30);
  assert.deepEqual(toasts, ["The planner has moved on."]);
  assert.ok(!row.children[1].disabled);
  bp.unmountBlueprint();
  row.replaceChildren();
});

test("a press joined across a remount, once taken, tells the rows and draws the answer", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  const answers = [];
  const { ctx, asked } = ctxBy((m, p) => (p === "/t/443/act" ? new Promise((r) => answers.push(r)) : null));
  bp.mountBlueprint(ctx);
  const row = w.document.getElementById("obeya-presses");
  row.replaceChildren(...bp.questionPresses(ctx, 443, view()));
  row.children[1].click();
  await tick();
  bp.unmountBlueprint();
  bp.mountBlueprint(ctx);
  row.replaceChildren(...bp.questionPresses(ctx, 443, view()));
  let sent = 0;
  const count = () => sent++;
  w.document.addEventListener(bp.QUESTION_SENT, count);
  answers[0](TAKEN_END);
  await tick(50);
  w.document.removeEventListener(bp.QUESTION_SENT, count);
  assert.equal(sent, 1, "the rows are told once");
  assert.deepEqual(shown(row), [["Update this issue", false], [bp.SENT, true], ["Reply to the planner", false]]);
  assert.equal(acts(asked).length, 1);
  bp.unmountBlueprint();
  row.replaceChildren();
});

// ---- Try it, said once whatever way the annex writes the host ----

test("the annex's own Try it host is matched by the address it opens, however it is written", async (t) => {
  if (!windowOr(t)) return;
  const { tryOf, beforeTry } = await mod("blueprint.js");
  const cases = [
    ["https://pr-443.preview.test:443/", "pr-443.preview.test:443"],
    ["http://pr-443.preview.test:80/", "pr-443.preview.test:80"],
    ["http://10.1:8080/", "10.1:8080"],
    ["https://[0:0:0:0:0:0:0:1]:8443/", "[0:0:0:0:0:0:0:1]:8443"],
    ["https://PR-443.Preview.Test/", "PR-443.Preview.Test"],
  ];
  for (const [url, host] of cases) {
    const tr = tryOf({ to: "review", try: { url, host } });
    assert.equal(beforeTry("#443 is ready to merge. Try it: " + host, tr), "#443 is ready to merge. Try it: ", url);
  }
  const tr = tryOf({ to: "review", try: { url: "https://pr-443.preview.test/", host: "x" } });
  assert.equal(beforeTry("Try it: pr-443.preview.test:8443", tr), null, "another port is another place");
  assert.equal(beforeTry("Try it: evil.example", tr), null, "another host is another place");
  assert.equal(beforeTry("Try it: http://pr-443.preview.test", tr), null);
});

test("in the chat, a Try it host written with its default port is said once", async (t) => {
  if (!windowOr(t)) return;
  const chat = await mod("chat.js");
  const bp = await mod("blueprint.js");
  const CHAT = { cid: "vx7fq9nw6", helper: "Mustikka", title: "T", kind: "ticket", ticket: 443, version: 3 };
  const lines = [{ seq: 8, at: 1, who: "status", text: "#443 is ready to merge. Try it: pr-443.preview.test:443", status: { n: 443, from: "build", to: "review", try: { url: "https://pr-443.preview.test:443/", host: "pr-443.preview.test:443" } } }];
  const { ctx } = ctxBy((m, p) => (p === "/t/443" || p === "/chats/" + CHAT.cid ? { ok: true, status: 200, body: { chat: CHAT, lines, busy: false } } : null));
  w.document.getElementById("obeya-stream").replaceChildren();
  chat.mountChat(ctx);
  bp.mountBlueprint(ctx);
  let link = null;
  for (let i = 0; i < 200 && !link; i++) {
    await tick();
    link = w.document.querySelector('[data-obeya-seq="8"] a.obeya-try');
  }
  assert.ok(link, "the link is drawn");
  assert.equal((link.parentElement.textContent.match(/Try it/g) || []).length, 1, "Try it said once");
  assert.equal(link.parentElement.textContent, "#443 is ready to merge. Try it: pr-443.preview.test");
  bp.unmountBlueprint();
});

// ---- A taken press is let go once a read started after its answer says the factory acted ----

test("after the factory acts on a taken answer, the next question's answers are on again and sent", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  const { ctx, asked } = ctxBy((m, p) => (p === "/t/443/act" ? { ok: true, status: 200, body: { view: view({ kind: "answer", choice: "update", at: 1000, stale: false }) } } : null));
  bp.mountBlueprint(ctx);
  const row = w.document.getElementById("obeya-presses");
  row.replaceChildren(...bp.questionPresses(ctx, 443, view()));
  pressOf(row, "Update this issue").click();
  await tick(30);
  assert.deepEqual(shown(row), [[bp.SENT, true], ["End this planning session", false], ["Reply to the planner", false]]);
  // Read after the take: the factory acted, and the planner asks again with the same labels.
  row.replaceChildren(...bp.questionPresses(ctx, 443, view(), bp.ticketRead(ctx)));
  assert.deepEqual(shown(row), [["Update this issue", false], ["End this planning session", false], ["Reply to the planner", false]]);
  pressOf(row, "Update this issue").click();
  await tick(30);
  assert.equal(acts(asked).length, 2, "the next question's Update is sent");
  // Another press waits in a later view: the taken one is let go, the other reads sent.
  row.replaceChildren(...bp.questionPresses(ctx, 443, view({ kind: "reply", choice: null, at: 1100, stale: false }), bp.ticketRead(ctx)));
  assert.deepEqual(shown(row), [["Update this issue", false], ["End this planning session", false], [bp.SENT, true]]);
  bp.unmountBlueprint();
  row.replaceChildren();
});

test("after the factory acts on a taken reply, a reply to the next question is sent", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  const { ctx, asked } = ctxBy((m, p) => (p === "/t/443/act" ? { ok: true, status: 200, body: { view: view({ kind: "reply", choice: null, at: 2000, stale: false }) } } : null));
  bp.mountBlueprint(ctx);
  const send = async (words) => {
    const f = bp.askReply(ctx, 443);
    f.querySelector("textarea").value = words;
    f.dispatchEvent(new w.Event("submit", { cancelable: true }));
    await tick(30);
    return f;
  };
  await send("first turn");
  const row = w.document.getElementById("obeya-presses");
  row.replaceChildren(...bp.questionPresses(ctx, 443, view(), bp.ticketRead(ctx)));
  assert.deepEqual(shown(row)[2], ["Reply to the planner", false]);
  const f2 = await send("second turn");
  assert.equal(f2.querySelector(".obeya-reply-said").textContent, "");
  assert.deepEqual(acts(asked).map((b) => b.text), ["first turn", "second turn"]);
  bp.unmountBlueprint();
  row.replaceChildren();
  const dlg = w.document.getElementById("obeya-confirm");
  if (dlg.open) dlg.close();
  dlg.replaceChildren();
});

test("a view from a read started before the take does not let the press go, whatever its logbook", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  const LOG = [{ who: "alice", kind: "comment", text: "a" }];
  const { ctx, asked } = ctxBy((m, p) => (p === "/t/443/act" ? { ok: true, status: 200, body: { view: { ...view({ kind: "answer", choice: "end", at: 300, stale: false }), logbook: LOG } } } : null));
  bp.mountBlueprint(ctx);
  const read = bp.ticketRead(ctx);
  const before = { ...view(), logbook: LOG };
  const row = w.document.getElementById("obeya-presses");
  row.replaceChildren(...bp.questionPresses(ctx, 443, before, read));
  pressOf(row, "End this planning session").click();
  await tick(30);
  row.replaceChildren(...bp.questionPresses(ctx, 443, before, read));
  assert.deepEqual(shown(row)[1], [bp.SENT, true], "the same view read before");
  row.replaceChildren(...bp.questionPresses(ctx, 443, { ...view(), logbook: [...LOG, ...LOG, ...LOG] }, read));
  assert.deepEqual(shown(row)[1], [bp.SENT, true], "a longer logbook from a read started before");
  row.children[1].disabled = false;
  row.children[1].click();
  await tick(30);
  assert.equal(acts(asked).length, 1);
  row.replaceChildren(...bp.questionPresses(ctx, 443, { ...view(), logbook: LOG }, bp.ticketRead(ctx)));
  assert.deepEqual(shown(row)[1], ["End this planning session", false], "a read started after the answer lets it go");
  bp.unmountBlueprint();
  row.replaceChildren();
});

test("a taken press whose answer has no question to draw is marked sent in every drawing", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  const { ctx, asked } = ctxBy((m, p) => (p === "/t/443/act" ? { ok: true, status: 200, body: { view: { issue: 443, actions: [], pending: null } } } : null));
  bp.mountBlueprint(ctx);
  const { row, pin, done } = rowAndPin(bp, ctx);
  pressOf(row, "End this planning session").click();
  await tick(30);
  assert.deepEqual(shown(pin)[1], [bp.SENT, true], "the pin");
  assert.deepEqual(shown(row)[1], [bp.SENT, true], "the row");
  assert.equal(acts(asked).length, 1);
  bp.unmountBlueprint();
  done();
});

test("drawings made before either is on the page are both drawn from a taken press", async (t) => {
  if (!windowOr(t)) return;
  const bp = await mod("blueprint.js");
  const { ctx } = ctxBy((m, p) => (p === "/t/443/act" ? TAKEN_END : null));
  bp.mountBlueprint(ctx);
  const a = bp.questionPresses(ctx, 443, view());
  const b = bp.questionPresses(ctx, 443, view());
  const row = w.document.getElementById("obeya-presses");
  const pin = w.document.createElement("div");
  w.document.body.append(pin);
  row.replaceChildren(...a);
  pin.replaceChildren(...b);
  pressOf(pin, "End this planning session").click();
  await tick(30);
  assert.deepEqual(shown(row)[1], [bp.SENT, true], "the drawing made first is drawn too");
  bp.unmountBlueprint();
  row.replaceChildren();
  pin.remove();
});

test("a Try it host with an empty port is not the place the link opens", async (t) => {
  if (!windowOr(t)) return;
  const { tryOf, beforeTry } = await mod("blueprint.js");
  const tr = tryOf({ to: "review", try: { url: "https://pr.test/", host: "pr.test" } });
  assert.equal(beforeTry("Try it: pr.test:", tr), null);
  assert.equal(beforeTry("Try it: pr.test", tr), "Try it: ");
});
