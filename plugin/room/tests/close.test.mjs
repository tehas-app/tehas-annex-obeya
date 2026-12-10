// Closing a ticket (D15, U5): the ways industry lists, the words a close
// reads as, the duplicate it names and the suggestions for it, and, in a
// browser's window, the Close dialog that asks first, keeps its yes busy
// until industry has answered, and shows a refusal in the dialog, which
// stays. The window is the oracle's jsdom, as tests/view.test.mjs borrows it.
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

// The vendored Solid reads a document as it loads: the view's modules load
// under a window, and with none to borrow these tests stay aside.
if (JSDOM) {
  const w = new JSDOM("<!doctype html><body></body>").window;
  globalThis.window = w;
  globalThis.document = w.document;
}
const close = JSDOM ? await import(new URL("../dist/view/close.js", import.meta.url).href) : {};
const { closeReasons, closeWords, dupOf, dupMatches, dupWhy, postedSaid, askClose, mountClose } = close;

const ROWS = [
  { n: 432, title: "Search box in the top bar", stage: "queue" },
  { n: 443, title: "Ticket page shows who asked", stage: "queue" },
  { n: 444, title: "Friendlier empty states", stage: "queue" },
  { n: 445, title: "Release notes from merged work", stage: "queue" },
  { n: 446, title: "Keyboard shortcuts in the chat", stage: "queue" },
  { n: 447, title: "Exports and reports", stage: "queue", isEpic: true },
  { n: 406, title: "Copy keeps the line breaks", stage: "ship" },
];

test("a close is offered only in the ways industry lists, and never on a list that does not read", (t) => {
  if (!JSDOM) return t.skip("the oracle's jsdom is not installed here (npm ci in the oracle folder)");
  assert.deepEqual(closeReasons({ reasons: ["completed", "not_planned", "duplicate"] }), ["completed", "not_planned", "duplicate"]);
  assert.deepEqual(closeReasons({ reasons: ["completed"] }), ["completed"]);
  assert.equal(closeReasons({ reasons: [] }), null);
  assert.equal(closeReasons({ reasons: ["completed", "completed"] }), null);
  assert.equal(closeReasons({ reasons: ["completed", "wontfix"] }), null);
  assert.equal(closeReasons({}), null);
  assert.equal(closeReasons(null), null);
});

test("how a close reads, and what its one comment holds", (t) => {
  if (!JSDOM) return t.skip("the oracle's jsdom is not installed here (npm ci in the oracle folder)");
  assert.equal(closeWords("completed", null), "done");
  assert.equal(closeWords("not_planned", null), "not planned");
  assert.equal(closeWords("duplicate", 432), "a duplicate of #432");
  assert.equal(postedSaid("completed", null, "Done in #446."), "One comment is posted on the ticket: the note, then who closed it and how.");
  assert.equal(postedSaid("not_planned", null, ""), "One comment is posted on the ticket: who closed it and how.");
  assert.equal(postedSaid("duplicate", 432, ""), "One comment is posted on the ticket: “Duplicate of #432”, then who closed it and how.");
});

test("a duplicate names its ticket by number or by a suggestion, and never itself", (t) => {
  if (!JSDOM) return t.skip("the oracle's jsdom is not installed here (npm ci in the oracle folder)");
  assert.equal(dupOf("#432 Search box in the top bar"), 432);
  assert.equal(dupOf(" 432"), 432);
  assert.equal(dupOf("search box"), null);
  assert.equal(dupWhy("duplicate", 446, null), "Name the ticket it duplicates.");
  assert.equal(dupWhy("duplicate", 446, 446), "#446 cannot duplicate itself.");
  assert.equal(dupWhy("duplicate", 446, 999), "");
  assert.equal(dupWhy("completed", 446, null), "");
});

test("the suggestions: open tickets that match the words or the digits, never the ticket itself, an epic or a shipped one", (t) => {
  if (!JSDOM) return t.skip("the oracle's jsdom is not installed here (npm ci in the oracle folder)");
  assert.deepEqual(dupMatches(ROWS, 446, "search box").map((t) => t.n), [432]);
  assert.deepEqual(dupMatches(ROWS, 446, "#44").map((t) => t.n), [443, 444, 445]);
  assert.deepEqual(dupMatches(ROWS, 446, "").map((t) => t.n), [432, 443, 444, 445]);
  const many = Array.from({ length: 12 }, (_, i) => ({ n: 500 + i, title: "T", stage: "queue" }));
  assert.equal(dupMatches(many, 1, "5").length, 8, "at most eight");
});

/** A page with the two dialogs and a fake annex. */
function openPage(answer) {
  const dom = new JSDOM(`<!doctype html><body><textarea id="obeya-box"></textarea><button id="from" class="obeya-btn">Close ticket</button>
<dialog class="obeya-confirm obeya-closing" id="obeya-closing" aria-labelledby="obeya-closing-title"></dialog>
<dialog class="obeya-confirm" id="obeya-confirm" aria-labelledby="obeya-confirm-title"></dialog></body>`, { pretendToBeVisual: true });
  const w = dom.window;
  w.HTMLDialogElement.prototype.showModal = function () { this.open = true; };
  w.HTMLDialogElement.prototype.close = function () { if (this.open) { this.open = false; this.dispatchEvent(new w.Event("close")); } };
  const sent = [], toasts = [];
  let closed = 0;
  const ctx = { document: w.document, source: { request: async (m, p, b) => { sent.push([m, p, b]); return answer(JSON.parse(b)); } }, toast: (t) => toasts.push(t) };
  const hooks = { tickets: () => ROWS, closed: async () => { closed++; }, said: (a) => a.body?.error ?? "Cannot read the factory now." };
  mountClose(ctx);
  return { w, d: w.document, ctx, hooks, sent, toasts, closedCount: () => closed };
}
const until = async (fn, ms = 2000) => { for (let t = 0; t < ms; t += 10) { const v = fn(); if (v) return v; await new Promise((r) => setTimeout(r, 10)); } return fn(); };
const submit = (w, dlg) => dlg.querySelector("form").dispatchEvent(new w.Event("submit", { cancelable: true }));
const choose = (dlg, label) => [...dlg.querySelectorAll("label.obeya-close-kind")].find((l) => l.textContent.trim() === label).querySelector("input").click();

test("the Close dialog asks how, then asks first, its yes busy until industry has answered", async (t) => {
  if (!JSDOM) return t.skip("the oracle's jsdom is not installed here (npm ci in the oracle folder)");
  let release;
  const held = new Promise((r) => (release = r));
  const { w, d, ctx, hooks, sent, toasts, closedCount } = openPage(() => held.then(() => ({ ok: true, status: 200, body: { said: "#455 is closed as done." } })));
  const from = d.getElementById("from");
  askClose(ctx, 455, ["completed", "not_planned", "duplicate"], from, hooks);
  const dlg = d.getElementById("obeya-closing"), ask = d.getElementById("obeya-confirm");
  const h = dlg.querySelector("h2");
  assert.ok(dlg.open && h.id === "obeya-closing-title" && h.textContent === "Close #455");
  const kinds = [...dlg.querySelectorAll("label.obeya-close-kind")];
  assert.equal(kinds.map((l) => l.textContent.trim()).join("|"), "Done|Not planned|Duplicate");
  assert.ok(kinds.every((l) => { const r = l.querySelector("input"); return r.type === "radio" && r.required && !r.checked; }));
  const note = dlg.querySelector("textarea");
  assert.ok(!note.required && note.maxLength === 2000 && note.closest("label").textContent.startsWith("Note (optional)"));
  assert.ok(dlg.querySelector(".obeya-close-dup").hidden);
  submit(w, dlg);
  assert.equal(ask.open, false, "with no way chosen it asks nothing");
  choose(dlg, "Done");
  note.value = "Done in #446 along the way.";
  submit(w, dlg);
  assert.ok(ask.open);
  assert.equal(ask.querySelector("h2").textContent, "Close #455 as done?");
  assert.equal(ask.querySelector("h2").id, "obeya-confirm-title");
  assert.match(ask.textContent, /One comment is posted on the ticket: the note, then who closed it and how\./);
  const yes = [...ask.querySelectorAll("button")].find((b) => b.textContent === "Close #455");
  assert.ok(yes.classList.contains("obeya-danger"));
  yes.click();
  assert.ok(yes.disabled && yes.getAttribute("aria-busy") === "true", "busy and off at once");
  assert.ok(from.disabled && from.getAttribute("aria-busy") === "true", "and so is the press that opened it");
  const esc = new w.Event("cancel", { cancelable: true });
  dlg.dispatchEvent(esc);
  assert.ok(esc.defaultPrevented, "Escape does not close it while the close is on its way");
  release();
  await until(() => !dlg.open && !ask.open);
  assert.deepEqual(JSON.parse(sent[0][2]), { kind: "close", reason: "completed", of: null, note: "Done in #446 along the way." });
  assert.deepEqual(toasts, ["#455 is closed as done."]);
  await until(() => closedCount() === 1);
  assert.equal(closedCount(), 1, "the parts read again once it is closed");
});

test("closing as a duplicate needs the ticket, never itself, and a refusal shows in the dialog, which stays", async (t) => {
  if (!JSDOM) return t.skip("the oracle's jsdom is not installed here (npm ci in the oracle folder)");
  const { w, d, ctx, hooks, sent, toasts } = openPage((b) =>
    b.of === 999 ? { ok: false, status: 409, body: { error: "There is no ticket #999 here." } } : { ok: true, status: 200, body: { said: "#446 is closed as a duplicate of #432." } });
  askClose(ctx, 446, ["completed", "not_planned", "duplicate"], null, hooks);
  const dlg = d.getElementById("obeya-closing"), ask = d.getElementById("obeya-confirm");
  const radio = dlg.querySelector('input[value="duplicate"]');
  radio.focus();
  choose(dlg, "Duplicate");
  assert.equal(d.activeElement, radio, "focus stays on the radio");
  const wrap = dlg.querySelector(".obeya-close-dup"), dup = wrap.querySelector("input");
  assert.ok(!wrap.hidden && dup.required && /^Duplicate of/.test(wrap.textContent));
  const list = d.getElementById(dup.getAttribute("list"));
  assert.equal(list.tagName, "DATALIST");
  dup.value = "search box";
  dup.dispatchEvent(new w.Event("input", { bubbles: true }));
  assert.deepEqual([...list.querySelectorAll("option")].map((o) => o.value), ["#432 Search box in the top bar"]);
  dup.value = "";
  dup.dispatchEvent(new w.Event("input", { bubbles: true }));
  submit(w, dlg);
  assert.equal(dup.validationMessage, "Name the ticket it duplicates.");
  assert.equal(ask.open, false);
  choose(dlg, "Done");
  submit(w, dlg);
  assert.equal(ask.querySelector("h2").textContent, "Close #446 as done?", "the hidden field no longer holds it back");
  [...ask.querySelectorAll("button")].find((b) => b.textContent === "Keep it open").click();
  choose(dlg, "Duplicate");
  dup.value = "#446";
  submit(w, dlg);
  assert.equal(dup.validationMessage, "#446 cannot duplicate itself.");
  assert.equal(ask.open, false);
  dup.value = "#999";
  dup.dispatchEvent(new w.Event("input", { bubbles: true }));
  submit(w, dlg);
  assert.equal(ask.querySelector("h2").textContent, "Close #446 as a duplicate of #999?");
  ask.querySelector(".obeya-btn.obeya-danger").click();
  const err = await until(() => { const e = dlg.querySelector(".obeya-close-error"); return !e.hidden && e.textContent ? e : null; });
  assert.equal(err.textContent, "There is no ticket #999 here.");
  assert.ok(dlg.open && !ask.open, "the dialog stays, the question goes");
  dup.value = "#432 Search box in the top bar";
  dup.dispatchEvent(new w.Event("input", { bubbles: true }));
  submit(w, dlg);
  assert.equal(ask.querySelector("h2").textContent, "Close #446 as a duplicate of #432?");
  assert.match(ask.textContent, /One comment is posted on the ticket: “Duplicate of #432”, then who closed it and how\./);
  ask.querySelector(".obeya-btn.obeya-danger").click();
  await until(() => !dlg.open);
  assert.deepEqual(JSON.parse(sent.at(-1)[2]), { kind: "close", reason: "duplicate", of: 432, note: null });
  assert.deepEqual(toasts, ["#446 is closed as a duplicate of #432."]);
});
