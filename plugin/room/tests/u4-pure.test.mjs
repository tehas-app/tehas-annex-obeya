// The ticket's pure parts (U4): the answers read at the seam, the stages
// from a ticket's state, the frozen band's words, the logbook's model,
// the preview's address and fit, and the choices this browser keeps. No
// network, no clock: what goes in and what comes out. The modules sit
// beside their drawing, and the kit's Solid reads a document when it
// loads, so they load under the oracle's jsdom, as the view test does.
// Under CI a missing jsdom fails them, so they never pass there unrun; on
// a checkout of one's own without the oracle they say so and stay aside.
import { createRequire } from "node:module";
import nodeTest from "node:test";
import assert from "node:assert/strict";

const requireFromOracle = createRequire(new URL("../prototype/oracle/package.json", import.meta.url));
let JSDOM = null;
try {
  JSDOM = requireFromOracle("jsdom").JSDOM;
} catch {
  // The pages step installs the oracle; a room run on a bare checkout has no document to borrow.
}
let topic, progress, log, preview;
if (JSDOM) {
  const w = new JSDOM("<!doctype html><html><body></body></html>", { url: "http://127.0.0.1:9/app/" }).window;
  for (const k of ["window", "document", "Node", "Element", "HTMLElement", "DocumentFragment", "Text", "Comment"]) globalThis[k] = w[k] ?? w;
  globalThis.window = w;
  globalThis.document = w.document;
  topic = await import(new URL("../dist/view/topic.js", import.meta.url).href);
  progress = await import(new URL("../dist/view/progress.js", import.meta.url).href);
  log = await import(new URL("../dist/view/log.js", import.meta.url).href);
  preview = await import(new URL("../dist/view/preview.js", import.meta.url).href);
}
/** A test that stays aside, saying why, where there is no document to load the modules under. */
const test = (name, fn) =>
  nodeTest(name, (t) => {
    if (JSDOM) return fn(t);
    const why = "the oracle's jsdom is not installed here (npm ci --ignore-scripts in prototype/oracle)";
    if (process.env.CI) assert.fail(why + ", and under CI these tests must run");
    t.skip(why);
  });

const VIEW_427 = {
  issue: 427,
  title: "Wizard keeps answers across a reload",
  url: "https://example.com/acme/acme-web/issues/427",
  state: { kind: "running", says: "Being worked on", tone: "run" },
  logbook: [
    { id: "opened", at: 1796679172, who: "alice", kind: "opened", text: "Wizard keeps answers across a reload" },
    { id: "c0", at: 1796751172, who: "tehas", kind: "", text: "Plan agreed. Building in 11 steps." },
    { id: "c1", at: 1796758372, who: "alice", kind: "", text: "Thanks." },
  ],
  progress: {
    stages: [
      { key: "idea", name: "Idea", mark: "done", fact: { text: "" } },
      { key: "line", name: "In line", mark: "done", fact: { text: "" } },
      { key: "plan", name: "Blueprint", mark: "done", fact: { text: "3 turns" } },
      { key: "prod", name: "Production", mark: "now", fact: { text: "step 6 of 11" } },
      { key: "review", name: "Review", mark: "todo", fact: { text: "" } },
      { key: "ship", name: "Shipped", mark: "todo", fact: { text: "" } },
    ],
    detail: { at: 3, tone: "prod", ticks: { at: 6, total: 11 }, rows: [[{ kind: "what", text: "Writing the code" }]] },
  },
  text: "## What\n\nKeep the answers.",
  changes_unread: false,
  tryIt: null,
  stage: "build",
  frozen: true,
};

test("a ticket's view reads at the seam, and a body that is not one reads as none", () => {
  const v = topic.readView(VIEW_427);
  assert.equal(v.issue, 427);
  assert.equal(v.stages.length, 6);
  assert.deepEqual(v.detail.ticks, { at: 6, total: 11 });
  assert.equal(v.frozen, true);
  assert.equal(topic.readView({ title: "no number" }), null);
  assert.equal(topic.readView(null), null);
  assert.equal(topic.readView([1, 2]), null);
});

test("a chat reads with the ticket it is about, a filed draft's once filed", () => {
  const c = topic.readChat({ chat: { cid: "w4z7rdk2a", helper: "Karpalo", title: "T", kind: "ticket", ticket: 427, filed: null, pinned: true } });
  assert.equal(topic.ticketOfChat(c), 427);
  const w = topic.readChat({ chat: { cid: "wk7r3p2tm", kind: "wizard", ticket: null, filed: 436 } });
  assert.equal(topic.ticketOfChat(w), 436);
  assert.equal(topic.readChat({ chat: { cid: "" } }), null);
});

test("the head offers Prioritize for a ticket in a release, never for an epic", () => {
  const c = topic.readChat({ chat: { cid: "a", helper: "H", title: "T", kind: "ticket", ticket: 427 } });
  const rows = topic.readRows({ tickets: [{ n: 427, release: "next", isEpic: false }, { n: 421, release: "next", isEpic: true }] });
  assert.equal(topic.headOf(c, rows.get(427), false).prio, 427);
  assert.equal(topic.headOf(c, rows.get(427), false).opens, "Open the ticket");
  const e = topic.readChat({ chat: { cid: "b", helper: "H", title: "Dark mode", kind: "epic", ticket: 421 } });
  const h = topic.headOf(e, rows.get(421), true);
  assert.equal(h.prio, null);
  assert.equal(h.opens, "Open the epic");
  assert.equal(h.logShow, true, "a logbook put away is brought back from the corner");
});

test("industry's stages are drawn as it gives them, the chat's naming only the stage it is at", () => {
  const v = topic.readView(VIEW_427);
  const chat = progress.stagesOf(v, "build", false);
  assert.deepEqual(chat.map((x) => x.name), ["Idea", "In line", "Blueprint", "Production", "Review", "Shipped"]);
  assert.deepEqual(chat.map((x) => x.small), ["", "", "", "step 6 of 11", "", ""]);
  const full = progress.stagesOf(v, "build", true);
  assert.equal(full[2].small, "3 turns", "the ticket view says what every stage says");
});

test("a view with no stages draws them from the ticket's own stage, from Idea", () => {
  const marks = (stage) => progress.stagesOf(null, stage, false).map((x) => x.mark).join(" ");
  assert.equal(marks("idea"), "now todo todo todo todo todo");
  assert.equal(marks("queue"), "done now todo todo todo todo");
  assert.equal(marks("review"), "done done done done wait todo");
  assert.equal(marks("ship"), "done done done done done done");
  assert.equal(marks("other"), "todo todo todo todo todo todo", "a stage Obeya does not know ticks none");
  const stop = progress.stagesOf(null, "stop", false);
  assert.equal(stop[3].name, "Production, paused");
});

test("a closed ticket has left the line: no stage current or ticked", () => {
  const v = topic.readView({ ...VIEW_427, stage: "ship", state: { kind: "done" }, logbook: [...VIEW_427.logbook, { at: 1, who: "alice", kind: "closed", reason: "not_planned" }] });
  assert.ok(progress.stagesOf(v, "ship", true).every((x) => x.mark === "todo"));
  assert.deepEqual(progress.closedOf(v), { says: "Closed (not planned)", as: "not planned" });
  const reopened = topic.readView({ ...VIEW_427, stage: "ship", logbook: [{ at: 1, who: "a", kind: "closed", reason: "completed" }, { at: 2, who: "a", kind: "reopened" }] });
  assert.equal(progress.closedOf(reopened), null);
});

test("the frozen band says it cannot be paused, in the prototype's words", () => {
  const [lead, rest] = progress.frozenWords(440, "build", "here");
  assert.equal(lead + rest, "#440 is frozen while it is being built. It cannot be paused or held until the work is done. Ask here how it is going; a change you ask for is kept and answered when the work is done.");
  assert.equal(progress.frozenWords(429, "plan", "in its chat")[0], "#429 is frozen while its blueprint is drawn.");
});

test("a session piece reads, and one that is not reads as none", () => {
  assert.deepEqual(progress.readPiece({ run: "work-440-1", live: true, next: 393, text: "x" }), { run: "work-440-1", live: true, next: 393, text: "x" });
  assert.equal(progress.readPiece("nope"), null);
  assert.equal(progress.readPiece({ next: -1 }).next, null);
});

test("the logbook: the opening heads it, the comments follow in order, labels from the row", () => {
  const v = topic.readView(VIEW_427);
  const rows = topic.readRows({ tickets: [{ n: 427, says: "Being worked on", stage: "build", labels: ["enhancement", 3], author: "alice" }] });
  const now = 1796758372 * 1000 + 5 * 60000;
  const m = log.logModel(v, rows.get(427), now);
  assert.equal(m.pill, "run");
  assert.equal(m.says, "Being worked on");
  assert.equal(m.by, "alice");
  assert.deepEqual(m.labels, ["enhancement"], "a label that is not text is never drawn");
  assert.equal(m.events.length, 2);
  assert.equal(m.events[1].head, " commented 5 min ago");
  assert.equal(m.preview, null);
});

test("a closing in the logbook says who closed it, as what, and what it duplicates", () => {
  const v = topic.readView({ ...VIEW_427, stage: "ship", state: { kind: "done" }, logbook: [{ at: 1000, who: "alice", kind: "closed", reason: "duplicate", of: 432 }] });
  const m = log.logModel(v, null, 1000 * 1000);
  assert.equal(m.says, "Closed (duplicate)");
  assert.equal(m.events[0].closed, true);
  assert.equal(m.events[0].dup, 432);
  assert.match(m.events[0].head, /^ closed this as a duplicate /);
});

test("a preview is offered while it serves, and never once shipped or on an address that is no web page", () => {
  assert.deepEqual(preview.previewOf({ url: "https://uat-454.acme.tehas/" }, "review"), { url: "https://uat-454.acme.tehas/", host: "uat-454.acme.tehas" });
  assert.equal(preview.previewOf({ url: "https://uat-454.acme.tehas/" }, "ship"), null);
  assert.equal(preview.previewOf({ url: "javascript:alert(1)" }, "build"), null);
  assert.equal(preview.servedAt("not a url"), null);
  assert.equal(preview.previewOf(null, "build"), null);
});

test("the picture is scaled to fit its stage whole, never past its own size", () => {
  assert.deepEqual(preview.fitOf(720, 450), { k: 0.5, left: 0, top: 0 });
  assert.equal(preview.fitOf(3000, 3000).k, 1);
  const f = preview.fitOf(720, 900);
  assert.equal(f.k, 0.5);
  assert.equal(f.top, (900 - 450) / 2);
});

test("this browser keeps a choice, forgets it, and a browser that keeps none is left as it is", () => {
  const store = new Map();
  const w = { localStorage: { getItem: (k) => store.get(k) ?? null, setItem: (k, v) => store.set(k, v), removeItem: (k) => store.delete(k) } };
  topic.keep(w, topic.LOG_HIDDEN, true);
  assert.equal(topic.kept(w, "obeya-log-hidden"), "1");
  topic.keep(w, log.PREVIEW_FOLDED, true);
  assert.equal(store.get("obeya-preview-folded"), "1");
  topic.keep(w, topic.LOG_HIDDEN, false);
  assert.equal(topic.kept(w, "obeya-log-hidden"), null);
  const refusing = { get localStorage() { throw new Error("denied"); } };
  assert.doesNotThrow(() => topic.keep(refusing, topic.LOG_HIDDEN, true));
  assert.equal(topic.kept(refusing, topic.LOG_HIDDEN), null);
});

test("a route's chat key changes with the chat and not with its view", () => {
  const r = (chat, view = null) => ({ chat, view, plan: false, list: null, q: "", m: null });
  assert.equal(topic.chatKey(r({ n: 427 })), topic.chatKey(r({ n: 427 }, "ticket")));
  assert.notEqual(topic.chatKey(r({ n: 427 })), topic.chatKey(r({ cid: "x" })));
  assert.equal(topic.chatKey(r(null)), "");
});
