// The change card and the point a press adds: the runs of lines a change
// keeps, takes out and puts in, the card's head, why a frozen ticket's
// text stays, and the card drawn in the chat's line, its presses gone once
// it is no longer open and Change the ticket off while its ticket is
// frozen. Nothing the part starts outlives it. The window is the oracle's
// jsdom, installed with the oracle (npm ci --ignore-scripts in
// prototype/oracle). Under CI a missing jsdom fails the window tests; on a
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
<div id="obeya-stream"></div><div id="obeya-thinking" hidden>One moment</div><textarea id="obeya-box"></textarea></body></html>`;

let w = null;
/** The window, made once, with the page's globals set. */
function win() {
  if (!w) {
    w = new JSDOM(PAGE, { url: "http://127.0.0.1:9/app/t/443", pretendToBeVisual: true }).window;
    for (const k of ["window", "document", "Node", "Element", "HTMLElement", "DocumentFragment", "Text", "Comment", "SVGElement", "MutationObserver", "Event", "MouseEvent"]) globalThis[k] = w[k] ?? w;
  }
  return w;
}
// The view's modules read the window as they load (Solid among them), so
// even the pure parts are loaded under it.
const mod = (name) => {
  win();
  return import(new URL("../dist/view/" + name, import.meta.url).href);
};
const tick = (ms = 10) => new Promise((r) => setTimeout(r, ms));
const until = async (fn, n = 200) => {
  for (let i = 0; i < n; i++) {
    const x = fn();
    if (x) return x;
    await tick();
  }
  return fn();
};

const WAS = "## What\n\nTicket page shows who asked.\n\n## Done when\n\nIt works the way it is described here.";
const NOW = "## What\n\nTicket page shows who asked.\n\n## Done when\n\nThe page also says when they asked.";

// ---- Pure ----

test("a change is the lines kept, the line taken out and the line put in", async (t) => {
  if (!windowOr(t)) return;
  const { editRuns } = await mod("edit.js");
  assert.deepEqual(editRuns(WAS, NOW), [
    { kind: "same", lines: ["## What", "", "Ticket page shows who asked.", "", "## Done when", ""] },
    { kind: "out", lines: ["It works the way it is described here."] },
    { kind: "in", lines: ["The page also says when they asked."] },
  ]);
  assert.deepEqual(editRuns("a", "a"), [{ kind: "same", lines: ["a"] }]);
  assert.deepEqual(editRuns("", "b"), [{ kind: "out", lines: [""] }, { kind: "in", lines: ["b"] }]);
});

test("a text too long to compare is shown as all taken out, then all put in", async (t) => {
  if (!windowOr(t)) return;
  const { editRuns } = await mod("edit.js");
  const big = Array.from({ length: 600 }, (_, i) => "line " + i).join("\n");
  const runs = editRuns(big, big + "\nmore");
  assert.deepEqual(runs.map((r) => [r.kind, r.lines.length]), [["out", 600], ["in", 601]]);
});

test("the card's head says where the change stands", async (t) => {
  if (!windowOr(t)) return;
  const { headOf } = await mod("edit.js");
  assert.equal(headOf(443, "open"), "Proposed change to #443 · not changed yet");
  assert.equal(headOf(443, "made"), "Changed");
  assert.equal(headOf(443, "replaced"), "Replaced by a later proposal");
  assert.equal(headOf(443, "stale"), "Not changed: #443's text changed since this was proposed");
});

test("a frozen ticket's text stays, said by why it is frozen, and only a list that reads says so", async (t) => {
  if (!windowOr(t)) return;
  const { frozenWhy, textFrozen } = await mod("edit.js");
  assert.equal(textFrozen(431, "build"), "#431 is frozen while it is being built, so its text stays as it is until that ends.");
  assert.equal(textFrozen(429, "plan"), "#429 is frozen while its blueprint is drawn, so its text stays as it is until that ends.");
  assert.equal(textFrozen(428, "queue"), "#428 is frozen while its epic is being worked on, so its text stays as it is until that ends.");
  const why = frozenWhy({ tickets: [{ n: 431, stage: "build", frozen: true }, { n: 443, stage: "queue", frozen: false }, { n: "x", frozen: true }] });
  assert.deepEqual([...why.keys()], [431]);
  for (const body of [null, "no", {}, { tickets: "x" }]) assert.equal(frozenWhy(body).size, 0, "no guess from " + JSON.stringify(body));
});

test("a change or a point that does not read whole is not drawn as one", async (t) => {
  if (!windowOr(t)) return;
  const { editOf, addsOf } = await mod("edit.js");
  assert.deepEqual(editOf({ n: 443, title: "T", was: "a", body: "b", state: "open" }), { n: 443, titleWas: "T", title: "T", was: "a", body: "b", state: "open", shaped: null });
  for (const e of [null, 1, { n: 0, title: "T", was: "a", body: "b", state: "open" }, { n: 443, title: "T", was: 1, body: "b", state: "open" }, { n: 443, title: "T", was: "a", body: "b" }]) assert.equal(editOf(e), null);
  assert.deepEqual(addsOf({ n: 444, point: "Say what to do." }), { n: 444, point: "Say what to do.", shaped: null });
  for (const a of [null, { n: 444, point: "" }, { n: 1.5, point: "x" }]) assert.equal(addsOf(a), null);
});

// ---- The window ----

test("the card marks the change and the point shows word for word, the annex's words as text only", async (t) => {
  if (!windowOr(t)) return;
  win();
  const { editCard, addsCard } = await mod("edit.js");
  let again = 0;
  const card = editCard({ n: 443, titleWas: "Old <b>title</b>", title: "<img src=x onerror=alert(1)>", was: WAS + "\n<script>x</script>", body: NOW, state: "open" }, () => again++);
  assert.equal(card.querySelector(".obeya-edit-head").textContent, "Proposed change to #443 · not changed yet");
  assert.ok(card.classList.contains("obeya-edit") && card.className.endsWith("-open"), card.className);
  assert.deepEqual([...card.querySelectorAll("del.obeya-edit-out")].map((x) => x.textContent), ["Old <b>title</b>", "It works the way it is described here.", "<script>x</script>"]);
  assert.deepEqual([...card.querySelectorAll("ins.obeya-edit-in")].map((x) => x.textContent), ["<img src=x onerror=alert(1)>", "The page also says when they asked."]);
  assert.equal(card.querySelector("details.obeya-edit-same summary").textContent, "6 lines unchanged");
  assert.equal(card.querySelectorAll("img, script, b").length, 0, "no markup from the annex's text");
  card.querySelector(".obeya-edit-foot .obeya-btn").click();
  assert.equal(again, 1);
  const made = editCard({ n: 443, titleWas: "T", title: "T", was: "a", body: "b", state: "made" }, () => again++);
  assert.equal(made.querySelector(".obeya-edit-head").textContent, "Changed");
  assert.equal(made.querySelector(".obeya-edit-foot"), null, "no Change it once made");
  const adds = addsCard({ n: 444, point: "<i>Say</i> what to do next." });
  assert.equal(adds.textContent, "Adds to #444's text, under “Agreed in the chat”:<i>Say</i> what to do next.");
  assert.equal(adds.querySelector("blockquote").textContent, "<i>Say</i> what to do next.");
  assert.equal(adds.querySelectorAll("i").length, 0);
});

const CHAT = { cid: "33fgjyswg", helper: "Mesimarja", title: "Ticket page shows who asked", kind: "ticket", ticket: 443, version: 3 };
const CHOICES = { offer: true, items: [{ id: "c1", label: "Change the ticket", enabled: true }, { id: "c2", label: "Not now", enabled: true }], chosen: null };
const edit = (state, body = NOW) => ({ n: 443, titleWas: CHAT.title, title: CHAT.title, was: WAS, body, base: "x", state });

test("in the chat, only an open change offers its presses, and Change the ticket is off while its ticket is frozen", async (t) => {
  if (!windowOr(t)) return;
  win();
  const chat = await mod("chat.js");
  const ed = await mod("edit.js");
  let lines = [
    { seq: 1, at: 1, who: "helper", text: "**#443** is waiting its turn." },
    { seq: 3, at: 1, who: "helper", text: "This changes #443's text as shown.", choices: CHOICES, edit: edit("replaced") },
    { seq: 5, at: 1, who: "helper", text: "This changes #443's text as shown.", choices: CHOICES, edit: edit("open", NOW.replace("also says when", "names who")) },
  ];
  let frozen = false;
  const asked = [];
  const source = {
    request: async (m, p) => {
      asked.push(m + " " + p);
      if (p === "/t/443" || p === "/chats/33fgjyswg") return { ok: true, status: 200, body: { chat: CHAT, lines: structuredClone(lines), busy: false } };
      if (p === "/tickets") return { ok: true, status: 200, body: { tickets: [{ n: 443, stage: frozen ? "build" : "queue", frozen }] } };
      return { ok: false, status: 404, body: null };
    },
    get: (p) => source.request("GET", p),
  };
  const ctx = { document: w.document, store: { state: { login: "alice", phase: "ready", needs: [] }, actions: { patch() {} } }, source, toast() {}, confirm: async () => false };
  chat.mountChat(ctx);
  ed.mountEdit(ctx);
  const press = () => [...w.document.querySelectorAll(".obeya-choice")].filter((b) => b.textContent === "Change the ticket");
  assert.ok(await until(() => w.document.querySelectorAll(".obeya-edit").length === 2), "both cards are drawn");
  assert.ok(await until(() => press().length === 1), "the replaced card offers no press: " + press().length);
  const [first, second] = w.document.querySelectorAll(".obeya-edit");
  assert.equal(first.querySelector(".obeya-edit-head").textContent, "Replaced by a later proposal");
  assert.equal(first.querySelector(".obeya-edit-foot"), null);
  assert.ok(!press()[0].disabled && !press()[0].title, "on while the ticket is not frozen");
  // Change it starts a request anew in the box.
  let typed = 0;
  w.document.getElementById("obeya-box").addEventListener("input", () => typed++);
  second.querySelector(".obeya-edit-foot .obeya-btn").click();
  assert.equal(w.document.getElementById("obeya-box").value, "Change the ticket: ");
  assert.equal(typed, 1, "said as typing, so the composer fits the box and updates its suggestions");
  // The ticket is frozen: the press turns off at the next read, saying why.
  frozen = true;
  assert.ok(await until(() => press()[0]?.disabled, 400), "off once its ticket is frozen");
  assert.equal(press()[0].title, "#443 is frozen while it is being built, so its text stays as it is until that ends.");
  const again = second.querySelector(".obeya-edit-foot .obeya-btn");
  assert.ok(again && !again.disabled, "Change it stays on");
  // Made: the card is drawn anew, and no press is left.
  lines = [lines[0], lines[1], { ...lines[2], choices: { ...CHOICES, chosen: "c1" }, edit: { ...lines[2].edit, state: "made" } }];
  await chat.reloadChat();
  assert.ok(await until(() => [...w.document.querySelectorAll(".obeya-edit-head")].some((h) => h.textContent === "Changed")));
  assert.ok(await until(() => press().length === 0), "no Change the ticket once made");
  ed.unmountEdit();
});

test("nothing the part starts outlives it: no read, timer or watch after it is ended", async (t) => {
  if (!windowOr(t)) return;
  win();
  const chat = await mod("chat.js");
  const ed = await mod("edit.js");
  const lines = [{ seq: 3, at: 1, who: "helper", text: "This changes #443's text as shown.", choices: CHOICES, edit: edit("open") }];
  let reads = 0;
  let late = null;
  const source = {
    request: async (m, p) => {
      if (p === "/t/443" || p === "/chats/33fgjyswg") return { ok: true, status: 200, body: { chat: CHAT, lines: structuredClone(lines), busy: false } };
      if (p === "/tickets") {
        reads++;
        // The read on its way when the part ends answers after it.
        await new Promise((r) => (late = r));
        return { ok: true, status: 200, body: { tickets: [{ n: 443, stage: "build", frozen: true }] } };
      }
      return { ok: false, status: 404, body: null };
    },
    get: (p) => source.request("GET", p),
  };
  const ctx = { document: w.document, store: { state: { login: "alice", phase: "ready", needs: [] }, actions: { patch() {} } }, source, toast() {}, confirm: async () => false };
  chat.mountChat(ctx);
  ed.mountEdit(ctx);
  assert.ok(await until(() => reads === 1 && late), "the tickets are read while an open change shows");
  ed.unmountEdit();
  late();
  await tick(1800);
  assert.equal(reads, 1, "no read after the part ended");
  const go = [...w.document.querySelectorAll(".obeya-choice")].find((b) => b.textContent === "Change the ticket");
  assert.ok(go && !go.disabled, "the answer that came late changed nothing");
  // A card drawn after the end is no longer watched: its line is drawn as its text.
  lines.push({ seq: 4, at: 1, who: "helper", text: "Later.", choices: CHOICES, edit: edit("replaced") });
  await chat.reloadChat();
  await tick(50);
  assert.ok(w.document.querySelector('[data-obeya-seq="4"]'), "the later line is drawn");
  assert.equal(w.document.querySelector('[data-obeya-seq="4"] .obeya-edit'), null, "the ended part draws no card for it");
});

test("a change or a point a plugin shaped says so, in its head and above the point", async (t) => {
  if (!windowOr(t)) return;
  win();
  const { editOf, addsOf, editCard, addsCard } = await mod("edit.js");
  const e = editOf({ n: 443, title: "T", was: "a", body: "b", state: "open", shaped: ["Spec interview"] });
  const card = editCard(e, () => {});
  assert.equal(card.querySelector(".obeya-edit-head").textContent, "Proposed change to #443 · not changed yet · Shaped with Spec interview");
  const two = editCard(editOf({ n: 443, title: "T", was: "a", body: "b", state: "made", shaped: ["Spec interview", "<b>Wiz</b>"] }), () => {});
  assert.equal(two.querySelector(".obeya-edit-head").textContent, "Changed · Shaped with Spec interview, <b>Wiz</b>");
  const adds = addsCard(addsOf({ n: 444, point: "Say what to do next.", shaped: ["Spec interview"] }));
  assert.equal(adds.querySelector(".obeya-shaped")?.textContent, "Shaped with Spec interview");
  assert.equal(adds.firstElementChild.className, "obeya-shaped", "the label comes first, as the prototype draws it");
  const plain = addsCard(addsOf({ n: 444, point: "x", shaped: [] }));
  assert.equal(plain.querySelector(".obeya-shaped"), null);
  assert.equal(editCard(editOf({ n: 443, title: "T", was: "a", body: "b", state: "open", shaped: [3] }), () => {}).querySelector(".obeya-edit-head").textContent, "Proposed change to #443 · not changed yet");
});

test("a press the chat left greyed after a lost answer is never turned on again by a thaw", async (t) => {
  if (!windowOr(t)) return;
  win();
  const chat = await mod("chat.js");
  const { editCard, settle } = await mod("edit.js");
  const root = w.document.createElement("div");
  const line = w.document.createElement("div");
  line.className = "obeya-say";
  line.append(editCard({ n: 443, titleWas: "T", title: "T", was: "a", body: "b", state: "open" }, () => {}));
  let sends = 0;
  const row = chat.choicesRow(CHOICES, async () => {
    sends++;
    return undefined;
  });
  root.append(line, row);
  const go = [...row.querySelectorAll("button")].find((b) => b.textContent === "Change the ticket");
  go.click();
  await tick();
  assert.ok(go.disabled && !go.hasAttribute("aria-busy"), "greyed, its answer lost");
  settle(root, new Map([[443, "frozen"]]));
  settle(root, new Map());
  assert.ok(go.disabled, "still off once the ticket thaws");
  go.click();
  assert.equal(sends, 1, "never sent twice");
  // A press turned off by a freeze alone comes back on with the thaw.
  const row2 = chat.choicesRow(CHOICES, async () => false);
  const line2 = line.cloneNode(false);
  line2.append(editCard({ n: 444, titleWas: "T", title: "T", was: "a", body: "b", state: "open" }, () => {}));
  root.append(line2, row2);
  const go2 = [...row2.querySelectorAll("button")].find((b) => b.textContent === "Change the ticket");
  settle(root, new Map([[444, "frozen"]]));
  assert.ok(go2.disabled && go2.title === "frozen");
  settle(root, new Map());
  assert.ok(!go2.disabled && !go2.title);
});

test("a click on the row that presses nothing keeps a frozen press coming back on with the thaw", async (t) => {
  if (!windowOr(t)) return;
  win();
  const chat = await mod("chat.js");
  const { editCard, settle } = await mod("edit.js");
  const root = w.document.createElement("div");
  const line = w.document.createElement("div");
  line.className = "obeya-say";
  line.append(editCard({ n: 445, titleWas: "T", title: "T", was: "a", body: "b", state: "open" }, () => {}));
  let sends = 0;
  const row = chat.choicesRow(CHOICES, async () => {
    sends++;
    return false;
  });
  root.append(line, row);
  const go = [...row.querySelectorAll("button")].find((b) => b.textContent === "Change the ticket");
  settle(root, new Map([[445, "frozen why"]]));
  assert.ok(go.disabled && go.title === "frozen why");
  row.dispatchEvent(new w.MouseEvent("click", { bubbles: true }));
  settle(root, new Map());
  assert.ok(!go.disabled && !go.title, "on again with the thaw, its frozen reason gone");
  assert.equal(sends, 0);
});

test("the listener a row gets for its presses ends with the part", async (t) => {
  if (!windowOr(t)) return;
  win();
  const chat = await mod("chat.js");
  const ed = await mod("edit.js");
  const root = w.document.createElement("div");
  const line = w.document.createElement("div");
  line.className = "obeya-say";
  line.append(ed.editCard({ n: 446, titleWas: "T", title: "T", was: "a", body: "b", state: "open" }, () => {}));
  const row = chat.choicesRow(CHOICES, async () => false);
  const on = [];
  const off = [];
  const add = row.addEventListener.bind(row);
  const remove = row.removeEventListener.bind(row);
  row.addEventListener = (k, f, o) => (on.push([k, f]), add(k, f, o));
  row.removeEventListener = (k, f, o) => (off.push([k, f]), remove(k, f, o));
  root.append(line, row);
  const ctx = { document: w.document, store: { state: { login: "alice", phase: "ready", needs: [] }, actions: { patch() {} } }, source: null, toast() {}, confirm: async () => false };
  ed.mountEdit(ctx);
  ed.settle(root, new Map());
  assert.equal(on.filter(([k]) => k === "click").length, 1, "one listener while the part is mounted");
  ed.unmountEdit();
  assert.deepEqual(off.filter(([k]) => k === "click").map(([, f]) => f), on.filter(([k]) => k === "click").map(([, f]) => f), "and it is taken off at the end");
});

test("a card's look comes only from the states the annex names", async (t) => {
  if (!windowOr(t)) return;
  win();
  const { editCard } = await mod("edit.js");
  const odd = editCard({ n: 443, titleWas: "T", title: "T", was: "a", body: "b", state: "open obeya-pwn" }, () => {});
  assert.equal(odd.className, "obeya-edit");
  assert.equal(editCard({ n: 443, titleWas: "T", title: "T", was: "a", body: "b", state: "stale" }, () => {}).className, "obeya-edit obeya-edit-stale");
});
