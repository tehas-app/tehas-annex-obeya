// The place to write a comment on a ticket (D54): what it says on a ticket,
// which press its words go by, and that a comment whose answer is lost is
// not posted twice. The pure parts are held by made up cases too, from a
// counter and not the clock, so a failure comes again. The place itself is
// drawn in the ticket view under the oracle's jsdom, as u4-mount does; under
// CI a missing one fails, on a checkout of one's own without the oracle these
// tests say so and stay aside.
import { createRequire } from "node:module";
import nodeTest from "node:test";
import assert from "node:assert/strict";

const requireFromOracle = createRequire(new URL("../prototype/oracle/package.json", import.meta.url));
let JSDOM = null;
try {
  JSDOM = requireFromOracle("jsdom").JSDOM;
} catch {
  // Not installed: the tests below say what that means here.
}
const test = (name, fn) =>
  nodeTest(name, (t) => {
    if (JSDOM) return fn(t);
    const why = "the oracle's jsdom is not installed here (npm ci --ignore-scripts in prototype/oracle)";
    if (process.env.CI) assert.fail(why + ", and under CI these tests must run");
    t.skip(why);
  });

const PAGE = `<!doctype html><html><head><base href="/app/"></head><body><div class="obeya-page"></div>
<dialog class="obeya-sheet" id="obeya-sheet"></dialog></body></html>`;
function openWindow() {
  const w = new JSDOM(PAGE, { url: "http://127.0.0.1:9/app/t/432?view=ticket", pretendToBeVisual: true }).window;
  for (const k of ["window", "document", "Node", "Element", "HTMLElement", "DocumentFragment", "Text", "Comment", "SVGElement", "MutationObserver", "Event", "MouseEvent"]) globalThis[k] = w[k] ?? w;
  globalThis.window = w;
  globalThis.document = w.document;
  w.HTMLDialogElement.prototype.showModal = function () { this.open = true; };
  w.HTMLDialogElement.prototype.close = function () { this.open = false; this.dispatchEvent(new w.Event("close")); };
  return w;
}
if (JSDOM) openWindow();
const load = (name) => import(new URL("../dist/view/" + name + ".js", import.meta.url).href);
const [comment, topic, ticket, forms] = JSDOM ? await Promise.all(["comment", "topic", "ticket", "forms"].map(load)) : [];

const said = (text, who = "Alice", more = 0) => ({ at: 1, who, kind: "", text, more });
const body = (o = {}) => ({ issue: 432, title: "Search box", state: { kind: "queued", says: "In line" }, you: "alice", text: "", logbook: [], actions: [], ...o });
const view = (o) => topic.readView(body(o));

test("the place says what a comment does on the ticket, and no more", () => {
  const spot = (o) => comment.spotOf(view(o));
  assert.equal(spot().title, "Write a comment");
  const locked = spot({ lock: "Comments wait until it stops.", millwright: { ask: { question: "Q?", options: [], answers: true } } });
  assert.deepEqual([locked.off, locked.lead], [true, "Comments wait until it stops."]);
  const ask = { question: "Per account?", options: ["Yes", "No", 7], answers: true };
  const asked = spot({ millwright: { ask } });
  assert.deepEqual([asked.title, asked.ask.options], ["Answer the millwright", ["Yes", "No"]]);
  assert.equal(spot({ millwright: { ask: { ...ask, answers: false } } }).ask, null, "words of one it would not count are no answer");
  assert.match(spot({ question: { answers: [] } }).lead, /reads them as the answer/);
  const no = spot({ question: { answers: [] }, actions: [{ kind: "reply", enabled: false, why: "Not one of its accounts." }] });
  assert.match(no.lead, /do not answer the factory's question: Not one of its accounts\./);
  const stopped = { state: { kind: "needs_person", says: "Stopped" } };
  assert.match(spot({ ...stopped, actions: [{ kind: "retry", text: "Retry", enabled: true }] }).lead, /does not start it again; Retry does\.$/);
  assert.match(spot({ ...stopped, actions: [{ kind: "retry", text: "Retry", enabled: false }] }).lead, /does not start it again\.$/, "a press that is off is not named");
  assert.match(spot(stopped).lead, /does not start it again\.$/);
});

test("only a refusal is said as one; an answer that did not come is not known", () => {
  const came = (status, b = null) => comment.cameOf({ ok: status === 200, status, body: b }).how;
  assert.deepEqual([200, 0, 500, 502, 504].map((s) => came(s)), ["posted", "unknown", "unknown", "unknown", "unknown"]);
  assert.equal(came(409, { error: "No." }), "refused");
  assert.equal(came(409, { error: "It waits.", ask: { question: "Q?", options: [] } }), "asks");
});

test("whatever is on the ticket, a comment is there once one more of the person's says the same", () => {
  let seed = 7;
  const next = (n) => (seed = (seed * 48271) % 2147483647) % n;
  const texts = ["+1", "It fails.", "It fails.\nTwice.", "x".repeat(2300), "x".repeat(2000) + "y".repeat(300)];
  // As industry sends it: line ends as the tracker keeps them, a long text cut.
  const sent = (t, who) => (t.length > 2000 ? said(t.slice(0, 2000) + "…", who, t.length - 2000) : said(t.replace(/\n/g, "\r\n"), who));
  for (let run = 0; run < 500; run++) {
    const words = texts[next(texts.length)];
    const log = Array.from({ length: next(6) }, () => sent(texts[next(texts.length)], ["alice", "ALICE", "bea", "tehas[bot]"][next(4)]));
    const before = view({ logbook: log });
    const s = comment.sendingOf(null, before, words, () => "p" + run);
    assert.equal(comment.isThere(s, before), false, "not there before it is posted");
    assert.equal(comment.sendingOf(s, view(), words, () => "other"), s, "the same words are the same press");
    assert.notEqual(comment.sendingOf(s, before, words + "!", () => "other").press, s.press, "other words are another");
    assert.equal(comment.isThere(s, view({ logbook: [...log, sent(words, "bea")] })), false, "another person's is not this one");
    assert.equal(comment.isThere(s, view({ logbook: [...log, sent(words, "alice")] })), true, "there once posted");
  }
});

/** The ticket view over an annex of the test's own; `post` answers a comment. */
async function openView(post) {
  const w = openWindow();
  const d = w.document;
  const world = { log: [], down: false, sent: [] };
  const ok = (b) => ({ ok: true, status: 200, body: b });
  const source = {
    get: async (path) => {
      if (path === "/t/432/view") return world.down ? { ok: false, status: 502, body: null } : ok(body({ logbook: world.log.slice() }));
      return path === "/t/432" ? ok({ chat: { cid: "w4z7rdk2a", kind: "ticket", ticket: 432 } }) : ok({ tickets: [{ n: 432, title: "Search box", stage: "queue" }] });
    },
    request: async (_m, _path, sent) => {
      world.sent.push(JSON.parse(sent));
      return post(world, JSON.parse(sent));
    },
  };
  const notes = [];
  forms.takeForms(d);
  ticket.mountTicket({ document: d, store: { state: {} }, source, toast: (t) => notes.push(t), confirm: async () => false });
  const until = async (cond) => {
    for (let i = 0; i < 100; i++) {
      const v = cond();
      if (v) return v;
      await new Promise((r) => setTimeout(r, 10));
    }
    return assert.fail("waited for " + cond);
  };
  const form = await until(() => d.querySelector("#obeya-sheet .obeya-comment-form:not([hidden])"));
  const area = form.querySelector("textarea");
  const go = form.querySelector("button[type=submit]");
  const type = (t) => {
    area.value = t;
    area.dispatchEvent(new w.Event("input", { bubbles: true }));
  };
  const press = async (t) => {
    if (t !== undefined) type(t);
    go.click();
    await until(() => !go.hasAttribute("aria-busy"));
  };
  return { w, d, world, notes, until, form, area, go, type, press };
}
const lost = { ok: false, status: 0, body: null };

test("the words are posted as typed, and the box stays the same element while the view is drawn again", async () => {
  const p = await openView((world, b) => (world.log.push(said(b.text)), { ok: true, status: 200, body: { url: "u" } }));
  p.area.focus();
  await p.press("  It fails.  ");
  assert.deepEqual([p.world.sent.length, p.world.sent[0].text, p.world.sent[0].answers_ask], [1, "It fails.", false]);
  assert.match(p.world.sent[0].press, /^[0-9a-f]{32}$/);
  assert.deepEqual([p.area.value, p.notes.at(-1)], ["", comment.DONE]);
  await p.until(() => p.d.querySelector("#obeya-sheet .obeya-comment"));
  assert.equal(p.d.querySelector("#obeya-sheet textarea"), p.area, "drawn round, not anew");
  assert.equal(p.d.activeElement, p.area, "and the keyboard is still on it");
  assert.equal(p.form.nextElementSibling, p.d.querySelector("#obeya-sheet .obeya-sheet-foot"));
  assert.equal(p.form.previousElementSibling, p.d.querySelector("#obeya-sheet .obeya-sheet-body"));
  await p.press("It fails.");
  assert.notEqual(p.world.sent[1].press, p.world.sent[0].press, "the same words said again on purpose are a comment of their own");
});

test("a comment whose answer is lost, and that is on the ticket, is found there and not sent again", async () => {
  const p = await openView((world, b) => (world.log.push(said(b.text)), lost));
  await p.press("It fails.");
  assert.deepEqual([p.world.sent.length, p.area.value, p.notes.at(-1)], [1, "", comment.DONE]);
});

test("one the ticket does not show yet is said as not known, and pressed again it is the same press", async () => {
  let n = 0;
  const p = await openView((world, b) => (n++ ? (world.log.push(said(b.text)), { ok: true, status: 200, body: {} }) : lost));
  await p.press("It fails.");
  assert.deepEqual([p.area.value, p.form.querySelector(".obeya-comment-said").textContent, p.go.textContent], ["It fails.", comment.UNKNOWN, "Check and post"]);
  // A ticket that cannot be read says nothing of it, so nothing is sent.
  p.world.down = true;
  await p.press();
  assert.deepEqual([p.world.sent.length, p.area.value], [1, "It fails."]);
  p.world.down = false;
  await p.until(() => p.form.isConnected);
  p.type("It fails.");
});

test("sent again, it goes by the same name, and other words by another", async () => {
  const p = await openView(() => lost);
  await p.press("It fails.");
  await p.press();
  await p.press("It fails again.");
  assert.equal(p.go.textContent, "Check and post");
  const [a, b, c] = p.world.sent;
  assert.equal(a.press, b.press);
  assert.notEqual(a.press, c.press);
  // Shown at last, it is known by itself.
  p.world.log.push(said("It fails again."));
  topic.ticketChanged(p.d);
  await p.until(() => p.area.value === "");
  assert.equal(p.notes.at(-1), comment.DONE);
  assert.equal(p.world.sent.length, 3);
});

test("a refusal is said in the annex's words, and the words stay", async () => {
  const p = await openView(() => ({ ok: false, status: 409, body: { error: "Comments wait until it stops." } }));
  await p.press("It fails.");
  assert.deepEqual([p.area.value, p.form.querySelector(".obeya-comment-said").textContent, p.go.textContent], ["It fails.", "Comments wait until it stops.", "Post the comment"]);
  await p.press("   ");
  assert.equal(p.world.sent.length, 1, "spaces are no comment");
});
