// The actions row (U5): the presses' order from what the annex says, an
// epic's own presses and its Ask for a blueprint words, the releases a
// ticket and an epic may move to, and, in a browser's window, a row kept
// to one line with More actions, Hold asking why, and a release busy until
// its move is made. The pure parts run on node alone; the window is the
// oracle's jsdom, as tests/view.test.mjs borrows it.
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
const acts = JSDOM ? await import(new URL("../dist/view/acts.js", import.meta.url).href) : {};
const { pressesOf, planOf, planSaid, releaseChoices, shipsWith, shipsOf, rest, ofKinds, FIRST } = acts;

const SLOTS = [
  { slot: "current", title: "0.8 Hiljainen Hirvi", units: [{ pin: { issue: 440 } }] },
  { slot: "next", title: "0.9 Ripeä Ilves", units: [{ pin: { epic: 412 } }, { pin: { epic: 415 } }, { pin: { epic: 421 } }] },
  { slot: "backlog", title: "0.10 Kirkas Kettu", units: [{ pin: { epic: 430 } }, { pin: { issue: 455 } }] },
];
const T = (n, stage, more = {}) => ({ n, title: "Ticket " + n, stage, release: "backlog", epic: null, isEpic: false, parts: [], hold: null, ...more });
const TICKETS = [
  T(455, "queue"),
  T(431, "stop", { epic: 430 }),
  T(424, "review", { epic: 421, release: "next" }),
  T(440, "build", { release: "current" }),
  T(415, "queue", { isEpic: true, parts: [416, 418, 419, 420], release: "next" }),
  T(416, "ship", { epic: 415, release: "next" }),
  T(418, "stop", { epic: 415, release: "next" }),
  T(419, "queue", { epic: 415, release: "next" }),
  T(420, "queue", { epic: 415, release: "next" }),
  T(421, "queue", { isEpic: true, parts: [422, 423, 424], release: "next" }),
  T(422, "ship", { epic: 421, release: "next" }),
  T(423, "ship", { epic: 421, release: "next" }),
  T(447, "queue", { isEpic: true, parts: [445, 450] }),
  T(445, "queue", { epic: 447 }),
  T(450, "queue", { epic: 447, hold: { reason: "Waits" } }),
];
const CLOSE = (enabled = true, why = null) => ({ kind: "close", text: "Close", enabled, why, reasons: ["completed", "not_planned", "duplicate"] });
const VIEWS = {
  455: { stage: "queue", actions: [{ kind: "top", text: "Move to the front", enabled: true }, { kind: "hold", text: "Hold", enabled: true }, CLOSE()] },
  431: { stage: "stop", actions: [{ kind: "retry", text: "Try again", enabled: true }, { kind: "hold", text: "Hold", enabled: true }, CLOSE()] },
  424: {
    stage: "review",
    tryIt: { url: "https://uat-454.example/" },
    actions: [{ kind: "hold", text: "Hold", enabled: true }, CLOSE()],
    progress: { detail: { rows: [[{ kind: "what" }], [{ kind: "link", href: "https://example.com/pull/454" }]] } },
  },
  440: {
    stage: "build",
    frozen: true,
    tryIt: { url: "https://uat-470.example/" },
    actions: [
      { kind: "hold", text: "Hold", enabled: false, why: "Work in progress is never pulled from the production line." },
      CLOSE(false, "#440 is being worked on. It can be closed once that ends."),
    ],
  },
  415: { actions: [{ kind: "top", text: "Move to the front", enabled: true }, CLOSE(false, "Epic #415 has 3 open tickets. Close them first.")] },
};
const world = (n, view = VIEWS[n] ?? null) => ({ n, view, tickets: TICKETS, slots: SLOTS });
/** The row's names as the scenarios read them. */
const names = (ps) =>
  ps.map((p) =>
    p.t === "prio" ? "Prioritize" : p.t === "hold" ? "Hold" : p.t === "act" ? p.label : p.t === "rel" ? "Release" : p.t === "ships" ? shipsWith(p.epic, p.in)
    : p.t === "preview" ? "Open preview" : p.t === "pr" ? "Open the pull request" : p.t === "plan" ? "Ask for a blueprint" : p.t === "front" ? "Move to the front"
    : p.epic ? "Close epic" : "Close ticket").join("|");

test("a ticket's presses: the safe and common first, its release, then the decisive ones, Close last", (t) => {
  if (!JSDOM) return t.skip("the oracle's jsdom is not installed here (npm ci in the oracle folder)");
  assert.equal(names(pressesOf(world(455), false)), "Prioritize|Hold|Move to the front|Release|Close ticket");
  assert.equal(names(pressesOf(world(431), false)), "Prioritize|Hold|Try again|Close ticket");
  assert.equal(names(pressesOf(world(424), false)), "Prioritize|Hold|Open preview|Open the pull request|Close ticket");
  assert.equal(names(pressesOf(world(440), false)), "Prioritize|Hold|Release|Open preview|Close ticket");
});

test("in the ticket view a ticket in an epic says which release it ships with, in the release's place", (t) => {
  if (!JSDOM) return t.skip("the oracle's jsdom is not installed here (npm ci in the oracle folder)");
  assert.equal(names(pressesOf(world(424), true)), "Prioritize|Hold|Ships with epic #421 in 0.9|Open preview|Open the pull request|Close ticket");
  assert.deepEqual(shipsOf(TICKETS.find((t) => t.n === 431), SLOTS), { epic: 430, in: "0.10" });
  assert.equal(shipsOf(TICKETS.find((t) => t.n === 455), SLOTS), null, "a ticket on its own chooses its own release");
});

test("what industry says off stays off, with its words", (t) => {
  if (!JSDOM) return t.skip("the oracle's jsdom is not installed here (npm ci in the oracle folder)");
  const ps = pressesOf(world(440), false);
  const hold = ps.find((p) => p.t === "hold"), close = ps.find((p) => p.t === "close");
  assert.equal(hold.on, false);
  assert.equal(hold.why, "Work in progress is never pulled from the production line.");
  assert.equal(close.on, false);
  assert.equal(close.why, "#440 is being worked on. It can be closed once that ends.");
});

test("a view that cannot be read offers no press, and a factory kept by labels offers only the preview and the pull request", (t) => {
  if (!JSDOM) return t.skip("the oracle's jsdom is not installed here (npm ci in the oracle folder)");
  assert.deepEqual(pressesOf(world(455, null), false), []);
  const labels = { n: 424, view: { ...VIEWS[424], actions: [] }, tickets: TICKETS.map((t) => ({ ...t, release: null })), slots: [] };
  assert.equal(names(pressesOf(labels, false)), "Open preview|Open the pull request");
  const unread = { ...world(424), view: { ...VIEWS[424], changes_unread: true } };
  assert.equal(names(pressesOf(unread, false)), "Prioritize|Hold|Open preview|Close ticket", "no pull request is offered that could not be read");
});

test("a close is never offered on a list of ways that does not read", (t) => {
  if (!JSDOM) return t.skip("the oracle's jsdom is not installed here (npm ci in the oracle folder)");
  const odd = { ...world(455), view: { ...VIEWS[455], actions: [{ kind: "close", enabled: true, reasons: ["completed", "completed"] }] } };
  assert.equal(names(pressesOf(odd, false)), "Prioritize|Release");
});

test("an epic's own presses: Prioritize, Ask for a blueprint, the front, its release, Close epic last", (t) => {
  if (!JSDOM) return t.skip("the oracle's jsdom is not installed here (npm ci in the oracle folder)");
  const ps = pressesOf(world(415), false);
  assert.equal(names(ps), "Prioritize|Ask for a blueprint|Move to the front|Release|Close epic");
  assert.equal(ps.at(-1).why, "Epic #415 has 3 open tickets. Close them first.");
  const first = { ...world(412, null), tickets: [...TICKETS, T(412, "queue", { isEpic: true, parts: [], release: "next" })] };
  assert.equal(names(pressesOf(first, false)), "Prioritize|Ask for a blueprint|Release", "the first in its release has no front to go to, and Close waits for its view");
});

test("Ask for a blueprint asks for the tickets not started, and says why the others are left out", (t) => {
  if (!JSDOM) return t.skip("the oracle's jsdom is not installed here (npm ci in the oracle folder)");
  const of = (k) => TICKETS.find((t) => t.n === k);
  const p415 = planOf(of(415), of);
  assert.deepEqual(p415.parts, [419, 420]);
  assert.equal(planSaid(415, 2, p415.left, []), "Asked for a blueprint for 2 tickets of epic #415. 1 is already further along and 1 is finished.");
  const p421 = planOf(of(421), of);
  assert.equal(p421.why, "No ticket of epic #421 waits for a blueprint: 1 is already further along and 2 are finished.");
  const p447 = planOf(of(447), of);
  assert.equal(planSaid(447, 1, p447.left, []), "Asked for a blueprint for 1 ticket of epic #447. 1 is on hold.");
  assert.equal(planSaid(447, 0, "", [{ n: 445, why: "It is held." }]), "No blueprint was asked for on epic #447. #445 was refused: It is held.");
  assert.equal(planOf({ n: 9, parts: [] }, of).why, "Epic #9 has no tickets yet.");
});

test("an epic never goes into the current release, which takes bugs and chores only", (t) => {
  if (!JSDOM) return t.skip("the oracle's jsdom is not installed here (npm ci in the oracle folder)");
  const first = (cs) => cs.map((c) => c.label.split(" ")[0]).join(" ");
  assert.equal(first(releaseChoices(SLOTS)), "0.8 0.9 0.10");
  assert.equal(first(releaseChoices(SLOTS, "next")), "0.9 0.10");
  assert.equal(first(releaseChoices(SLOTS, "current")), "0.8 0.9 0.10", "an epic already there keeps it");
});

test("industry's presses keep the row's order by kind", (t) => {
  if (!JSDOM) return t.skip("the oracle's jsdom is not installed here (npm ci in the oracle folder)");
  const xs = ["close", "retry", "weird", "top", "release", "hold", "reply"].map((kind) => ({ kind }));
  assert.deepEqual(ofKinds(xs, FIRST).map((a) => a.kind), ["hold", "top"]);
  assert.deepEqual(rest(xs).map((a) => a.kind), ["release", "retry", "weird", "close"], "words of one's own are another dialog's");
});

test("a Refine an industry still lists is not drawn", (t) => {
  if (!JSDOM) return t.skip("the oracle's jsdom is not installed here (npm ci in the oracle folder)");
  const w = world(455);
  const refine = { kind: "refine", text: "Refine", enabled: true };
  const view = { ...w.view, actions: [refine, ...w.view.actions] };
  assert.deepEqual(pressesOf({ ...w, view }, false), pressesOf(w, false));
  assert.deepEqual(pressesOf({ ...w, view }, true), pressesOf(w, true));
});

// ---- In a window ----

/** A page with the chat's landmarks, under its base, and a fake annex. */
async function openPage(answers) {
  const dom = new JSDOM(`<!doctype html><html><head><base href="/app/"></head><body>
<div id="obeya-stream"></div><textarea id="obeya-box"></textarea>
<section class="obeya-acts-panel"><div class="obeya-t-actions obeya-presses" id="obeya-presses" role="group" aria-label="Actions" hidden></div></section>
<dialog id="obeya-sheet"></dialog><dialog id="obeya-closing"></dialog><dialog id="obeya-confirm"></dialog></body></html>`, { url: "http://127.0.0.1:9/app/t/455", pretendToBeVisual: true });
  const w = dom.window;
  for (const k of ["window", "document", "Node", "Element", "HTMLElement", "DocumentFragment", "Text", "Comment", "SVGElement", "MutationObserver", "Event", "MouseEvent"]) globalThis[k] = w[k] ?? w;
  // jsdom has no modal dialogs: the page's own stand-in, as the oracle's.
  w.HTMLDialogElement.prototype.showModal = function () { this.open = true; };
  w.HTMLDialogElement.prototype.close = function () { if (this.open) { this.open = false; this.dispatchEvent(new w.Event("close")); } };
  const asked = [];
  const source = {
    request: async (method, path, body) => {
      asked.push([method, path, body]);
      const a = await answers(method, path, body);
      return a;
    },
  };
  source.get = (path) => source.request("GET", path);
  const toasts = [];
  const needs = [];
  const ctx = { document: w.document, store: { state: { needs: [] }, actions: { patch: (p) => needs.push(p) } }, source, toast: (t) => toasts.push(t), confirm: async () => false };
  return { w, d: w.document, ctx, asked, toasts, needs };
}
const ok = (body) => ({ ok: true, status: 200, body });
const settled = () => new Promise((r) => setTimeout(r, 30));
const until = async (fn, ms = 2000) => { for (let t = 0; t < ms; t += 10) { const v = fn(); if (v) return v; await new Promise((r) => setTimeout(r, 10)); } return fn(); };
/** The default world's answers, with `over` first. */
const fixture = (over = () => null) => async (method, path, body) =>
  over(method, path, body)
  ?? (path === "/tickets" ? ok({ tickets: TICKETS })
    : path === "/releases" ? ok({ slots: SLOTS })
    : path === "/state" ? ok({ needs: [] })
    : /^\/t\/\d+\/view$/.test(path) ? ok(VIEWS[+path.split("/")[2]] ?? { actions: [] })
    : ok({ said: "done" }));

test("the row under the box: its presses, More actions last and hidden while everything fits", async (t) => {
  if (!JSDOM) return t.skip("the oracle's jsdom is not installed here (npm ci in the oracle folder)");
  const { d, ctx } = await openPage(fixture());
  acts.mountActs(ctx);
  const row = d.getElementById("obeya-presses");
  await until(() => !row.hidden);
  const shown = [...row.children].filter((k) => !k.matches(".obeya-more")).map((k) => (k.querySelector("select") ? "Release" : k.textContent.trim()));
  assert.deepEqual(shown, ["Prioritize", "Hold", "Move to the front", "Release", "Close ticket"]);
  const more = row.lastElementChild;
  assert.ok(more.matches(".obeya-more") && more.hidden, "More actions closes the row, hidden while everything fits");
  assert.equal(more.querySelector("button.obeya-more-btn").getAttribute("aria-expanded"), "false");
  assert.equal(d.querySelector('#obeya-presses select[aria-label="Release of #455"]').selectedOptions[0].textContent, "0.10 (backlog)");
});

test("presses that do not fit one line go into More actions, whose stand-ins press the real ones", async (t) => {
  if (!JSDOM) return t.skip("the oracle's jsdom is not installed here (npm ci in the oracle folder)");
  let release;
  const held = new Promise((r) => (release = r));
  const { w, d, ctx, asked } = await openPage(fixture((m, p) => (m === "POST" && p === "/t/455/act" ? held.then(() => ok({ said: "done" })) : null)));
  const H = w.HTMLElement.prototype;
  const inRow = (e) => !!e.parentElement?.matches(".obeya-in-sheet");
  Object.defineProperty(H, "offsetTop", { configurable: true, get() { if (!inRow(this)) return 0; const s = [...this.parentElement.children].filter((k) => !k.classList.contains("obeya-over") && !k.hidden); return s.indexOf(this) >= 3 ? 40 : 0; } });
  Object.defineProperty(H, "offsetHeight", { configurable: true, get() { return inRow(this) ? 30 : 0; } });
  const row = acts.actsRow(ctx, 455);
  d.getElementById("obeya-sheet").append(row);
  const wrap = await until(() => { const m = row.querySelector(":scope > .obeya-more"); return m && !m.hidden && row.querySelectorAll(".obeya-over").length === 3 ? m : null; });
  assert.ok(wrap, "three presses left the row: " + row.outerHTML.replace(/<svg.*?<\/svg>/g, ""));
  const over = [...row.querySelectorAll(":scope > .obeya-over")].map((k) => (k.querySelector("select") ? "Release" : k.textContent.trim()));
  assert.deepEqual(over, ["Move to the front", "Release", "Close ticket"]);
  const btn = wrap.querySelector("button.obeya-more-btn"), menu = wrap.querySelector(".obeya-more-menu");
  assert.equal(btn.getAttribute("aria-controls"), menu.id);
  assert.equal(menu.getAttribute("role"), "group");
  btn.click();
  assert.equal(btn.getAttribute("aria-expanded"), "true");
  const item = [...menu.querySelectorAll("button.obeya-more-item")].find((b) => b.textContent === "Move to the front");
  assert.ok(menu.querySelector("label.obeya-more-rel select"), "the release has a stand-in of its own");
  item.click();
  assert.equal(await until(() => btn.getAttribute("aria-busy") === "true"), true, "More actions is busy while the press it holds is on its way");
  await until(() => asked.some(([m, p]) => m === "POST" && p === "/t/455/act"));
  release();
  await until(() => btn.getAttribute("aria-busy") !== "true");
  assert.notEqual(btn.getAttribute("aria-busy"), "true", "and free once it is made");
  const sent = asked.find(([m, p]) => m === "POST" && p === "/t/455/act");
  assert.deepEqual(JSON.parse(sent[2]), VIEWS[455].actions[0], "the offered press goes as industry sent it");
  delete H.offsetTop;
  delete H.offsetHeight;
});

test("Hold asks why in a dialog, needs a reason, and is busy until it is held", async (t) => {
  if (!JSDOM) return t.skip("the oracle's jsdom is not installed here (npm ci in the oracle folder)");
  let release;
  const held = new Promise((r) => (release = r));
  const { d, ctx, asked } = await openPage(fixture((m, p) => (m === "POST" && p === "/t/455/act" ? held.then(() => ok({ said: "@ana pressed hold on #455" })) : null)));
  acts.askHold(ctx, 455);
  const dlg = d.getElementById("obeya-confirm");
  const form = dlg.querySelector("form.obeya-hold-form"), why = form.querySelector("input.obeya-hold-why");
  assert.ok(dlg.open);
  assert.equal(form.querySelector("h2").id, "obeya-confirm-title");
  assert.equal(form.querySelector("h2").textContent, "Hold #455");
  assert.ok(why.required && why.maxLength === 300 && why.placeholder === "Why hold it?" && why.getAttribute("aria-label") === "Why hold #455");
  assert.equal(d.activeElement, why, "the reason box has the focus");
  const go = [...form.querySelectorAll("button[type=submit]")].find((b) => b.textContent === "Hold");
  form.dispatchEvent(new d.defaultView.Event("submit", { cancelable: true }));
  await settled();
  assert.ok(!asked.some(([m]) => m === "POST"), "with no reason nothing is held");
  why.value = "Waiting on the design review";
  form.dispatchEvent(new d.defaultView.Event("submit", { cancelable: true }));
  assert.ok(go.disabled && go.getAttribute("aria-busy") === "true", "busy and off at once");
  release();
  await until(() => !dlg.open);
  assert.equal(dlg.open, false, "the dialog closes once it is held");
  assert.deepEqual(JSON.parse(asked.find(([m]) => m === "POST")[2]), { kind: "hold", reason: "Waiting on the design review" });
});

test("a release chosen is busy and shows the release it is in now until the move is made", async (t) => {
  if (!JSDOM) return t.skip("the oracle's jsdom is not installed here (npm ci in the oracle folder)");
  let release;
  const moved = new Promise((r) => (release = r));
  let slots = SLOTS, tickets = TICKETS;
  const { d, ctx, asked, toasts } = await openPage(fixture((m, p) => {
    if (p === "/releases/move") return moved.then(() => { tickets = TICKETS.map((x) => (x.n === 455 ? { ...x, release: "next" } : x)); return ok({ ok: true, said: "#455 is in 0.9 now." }); });
    if (p === "/tickets") return ok({ tickets });
    if (p === "/releases") return ok({ slots });
    return null;
  }));
  acts.mountActs(ctx);
  const sel = () => d.querySelector('#obeya-presses select[aria-label="Release of #455"]');
  await until(sel);
  const s = sel();
  s.value = "next";
  s.dispatchEvent(new d.defaultView.Event("change", { bubbles: true }));
  const now = sel();
  assert.ok(now.disabled && now.getAttribute("aria-busy") === "true", "off and busy while it moves");
  assert.equal(now.selectedOptions[0].textContent, "0.10 (backlog)", "it shows the release it is in now");
  await settled();
  assert.deepEqual(JSON.parse(asked.find(([, p]) => p === "/releases/move")[2]), { pin: { issue: 455 }, to: "next" });
  release();
  await until(() => !sel().disabled);
  assert.equal(sel().selectedOptions[0].textContent, "0.9 (next)", "once moved it shows the new one, and is free");
  assert.ok(toasts.includes("#455 is in 0.9 now."), "industry's sentence shows");
});

test("two copies of the page's code fitting one row agree on it, and leave it be once fitted", async (t) => {
  if (!JSDOM) return t.skip("the oracle's jsdom is not installed here (npm ci in the oracle folder)");
  // The oracle can load a page's modules twice onto one document: a second
  // copy of this module, with a fitter of its own on the same row. Two
  // fitters that each put their More actions last answer each other's
  // writes forever, and starve every timer. A watcher of the test's own
  // counts the writes and, past any sane number, takes the row out of the
  // page, which lets the fitters go: the test ends instead of hanging.
  const copy = await import(new URL("../dist/view/acts.js?second-copy", import.meta.url).href);
  const { w, d } = await openPage(fixture());
  const row = d.createElement("div");
  row.className = "obeya-t-actions";
  for (const name of ["Prioritize", "Hold", "Close ticket"]) {
    const b = d.createElement("button");
    b.className = "obeya-btn";
    b.textContent = name;
    row.append(b);
  }
  d.body.append(row);
  let writes = 0;
  const count = new w.MutationObserver((recs) => {
    writes += recs.length;
    if (writes > 500) row.remove();
  });
  count.observe(row, { childList: true, subtree: true, attributes: true });
  acts.fitRow(row);
  copy.fitRow(row);
  row.firstElementChild.disabled = true;
  await settled();
  count.disconnect();
  assert.ok(row.isConnected, "the fitters fought over the row (" + writes + " writes)");
  assert.equal(row.querySelectorAll(":scope > .obeya-more").length, 1, "one More actions, last");
  assert.ok(row.lastElementChild.matches(".obeya-more"));
  assert.ok(writes < 50, writes + " writes");
});
