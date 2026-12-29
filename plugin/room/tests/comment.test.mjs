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

// A ticket at the code host, industry before it and a page over both, all made
// up from `seed`: the page may show an old view, a press may be lost before or
// after it posted, or land late, and industry may have lost its name since.
const HEAD = "x".repeat(2000);
const TEXTS = ["+1", "It fails.", "It fails.\nTwice.", HEAD, HEAD + " first end", HEAD + " other end", HEAD + " first end, mended"];
// As industry sends it: line ends as the tracker keeps them, a long text cut.
const sent = (t, who) => (t.length > 2000 ? said(t.slice(0, 2000) + "…", who, t.length - 2000) : said(t.replace(/\n/g, "\r\n"), who));
async function madeUp(seed, steps) {
  let at = seed;
  const next = (n) => (at = (at * 48271) % 2147483647) % n;
  const pick = (list) => list[next(list.length)];
  const ticket = Array.from({ length: next(4) }, () => ({ who: pick(["alice", "bea", "tehas[bot]"]), text: pick(TEXTS) }));
  const before = new Map(TEXTS.map((t) => [t, ticket.filter((e) => e.who === "alice" && e.text === t).length]));
  const on = (t) => ticket.filter((e) => e.who === "alice" && e.text === t).length;
  const read = () => view({ logbook: ticket.map((e) => sent(e.text, pick([e.who, e.who.toUpperCase()]))) });
  const keys = new Map(); // by a press's name: "posted", "open", or gone
  const late = [];
  const done = new Map(TEXTS.map((t) => [t, 0]));
  const warned = new Map(TEXTS.map((t) => [t, 0]));
  const told = new Map(TEXTS.map((t) => [t, 0])); // of those that came while others were in the box
  const lose = { ok: false, status: 0, body: null };
  let names = 0;
  let down = false;
  let shown = read();
  const k = comment.nothingKept();
  const ways = {
    look: async () => (down ? null : read()),
    post: async (p) => {
      assert.equal(down && p.doubt, false, "nothing is sent again while the ticket cannot be read");
      const key = keys.get(p.press);
      if (key === "posted") return next(3) ? { ok: true, status: 200, body: { url: "u" } } : lose;
      if (key === "open") return { ok: false, status: 409, body: { error: "It is on its way." } };
      const how = pick(["ok", "ok", "refused", "lost before", "lost after", "forgotten", "late"]);
      if (how === "refused") return { ok: false, status: 409, body: { error: "No." } };
      if (how === "lost before") return lose;
      if (how === "late") return keys.set(p.press, "open"), late.push(p), lose;
      ticket.push({ who: "alice", text: p.words });
      if (how !== "forgotten") keys.set(p.press, "posted");
      return how === "ok" ? { ok: true, status: 200, body: { url: "u" } } : lose;
    },
  };
  const trail = [];
  for (let i = 0; i < steps; i++) {
    const what = pick(["type", "press", "press", "press", "land", "show", "down"]);
    const words = k.text;
    trail.push(what + (what === "press" ? " " + TEXTS.indexOf(words) : ""));
    let gone = false;
    if (what === "type") k.text = pick(TEXTS);
    else if (what === "down") down = !down;
    else if (what === "land" && late.length) {
      const p = late.shift();
      ticket.push({ who: "alice", text: p.words });
      keys.set(p.press, "posted");
    } else if (what === "show") {
      if (!down) shown = read();
      gone = comment.seen(k, shown);
    } else if (what === "press" && words) gone = await comment.press(k, shown, ways, () => "p" + names++);
    const story = `seed ${seed}: ${trail.join(", ")}`;
    assert.equal(k.busy, false, story);
    if (what === "press" || what === "show") assert.equal(k.text, gone ? "" : words, "the words leave the box when they are posted, and only then; " + story);
    if (gone) done.set(words, done.get(words) + 1);
    for (const t of k.landed.splice(0)) told.set(t, told.get(t) + 1);
    for (const t of TEXTS) assert.ok(done.get(t) + told.get(t) <= on(t) - before.get(t), "words are said to be on the ticket oftener than this page's comments say them; " + story);
    if (words && k.said === comment.LIKE) warned.set(words, warned.get(words) + 1);
    for (const t of TEXTS) {
      const open = k.presses.some((p) => p.words === t && p.doubt) ? 1 : 0;
      assert.ok(on(t) - before.get(t) <= done.get(t) + told.get(t) + open + (t.length > 2000 ? warned.get(t) : 0), "a comment stands there once more than it was pressed; " + story);
    }
  }
  return { done, warned };
}

test("whatever is lost and however old the view, only words on the ticket leave the box, and none is posted twice", async () => {
  let done = 0;
  let warned = 0;
  for (let seed = 1; seed <= 3000; seed++) {
    const r = await madeUp(seed, 24);
    for (const t of TEXTS) {
      done += r.done.get(t);
      warned += r.warned.get(t);
    }
  }
  assert.ok(done > 3000 && warned > 300, `the cases reach both ends: ${done} posted, ${warned} told of one alike`);
});

test("a comment that came cut is only one that begins alike, and another person's is none", () => {
  const v = (...log) => view({ logbook: log });
  const long = HEAD + " first end";
  assert.deepEqual([comment.wholeOn(v(sent(long, "alice")), long), comment.likeOn(v(sent(long, "ALICE")), long)], [0, 1]);
  assert.equal(comment.likeOn(v(sent(long, "alice")), HEAD), 0, "one that is longer than the words");
  assert.deepEqual([comment.wholeOn(v(sent("a\nb", "ALICE")), "a\nb"), comment.wholeOn(v(sent("a", "bea")), "a"), comment.likeOn(v(sent(long, "bea")), long)], [1, 0, 0]);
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

const refusal = { ok: false, status: 409, body: { error: "No." } };
for (const [how, second] of [["is lost too", lost], ["is refused, and pressed again", refusal]])
  test("a long comment that lands late does not pass for one with another end that " + how, async () => {
    let n = 0;
    const p = await openView(() => (n++ ? second : lost));
    await p.press(HEAD + " first end");
    p.world.log.push(sent(HEAD + " first end", "alice"));
    await p.press(HEAD + " other end");
    if (second === refusal) await p.press();
    assert.equal(p.area.value, HEAD + " other end", "it was never posted, so its words stay");
    assert.ok(!p.notes.includes(comment.DONE));
    assert.equal(p.form.querySelector(".obeya-comment-said").textContent, second === refusal ? "No." : comment.LIKE);
  });

test("words that came to the ticket while others stood in the box are posted anew when they are written again", async () => {
  let n = 0;
  const p = await openView((world, b) => (n++ ? (world.log.push(said(b.text)), { ok: true, status: 200, body: {} }) : lost));
  await p.press("Yes");
  p.type("Something else");
  p.world.log.push(said("Yes"));
  topic.ticketChanged(p.d);
  await p.until(() => p.d.querySelector("#obeya-sheet .obeya-comment"));
  await p.until(() => p.notes.includes(comment.landed("Yes")));
  assert.equal(p.area.value, "Something else");
  await p.press("Yes");
  assert.deepEqual([p.world.sent.length, p.world.log.length, p.area.value], [2, 2, ""], "the answer to another question");
  assert.notEqual(p.world.sent[1].press, p.world.sent[0].press);
});

test("words whose end is not known are still looked for after others were pressed", async () => {
  let n = 0;
  const p = await openView((world, b) => [() => lost, () => refusal, () => (world.log.push(said(b.text)), { ok: true, status: 200, body: {} })][n++]());
  await p.press("It fails.");
  await p.press("Another.");
  await new Promise((r) => setTimeout(r, 50));
  // It lands, and the view on the screen does not show it yet.
  p.world.log.push(said("It fails."));
  await p.press("It fails.");
  assert.deepEqual([p.world.sent.length, p.world.log.length, p.area.value, p.notes.at(-1)], [2, 1, "", comment.DONE]);
});
