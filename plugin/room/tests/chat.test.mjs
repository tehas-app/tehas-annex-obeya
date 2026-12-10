// The chat's pure parts: a line of a kind the view does not know is drawn
// as a turn of the helper's (D31), mentions split from the text, and the
// message sent: a stale version sent once more, a call never answered said
// as unread. Then the lines under a window: an unknown kind drawn as its
// text with nothing of its blocks. The view's modules load Solid, which
// wants a document: the oracle's jsdom lends one, and where the oracle has
// not been installed these tests stay aside.
import { createRequire } from "node:module";
import test from "node:test";
import assert from "node:assert/strict";

const requireFromOracle = createRequire(new URL("../prototype/oracle/package.json", import.meta.url));
let JSDOM = null;
try {
  JSDOM = requireFromOracle("jsdom").JSDOM;
} catch {
  // The pages step installs the oracle.
}

const PAGE = `<!doctype html><html><head><base href="/app/"></head><body>
<div id="obeya-stream"></div><div id="obeya-thinking" hidden>One moment</div></body></html>`;

let w = null;
function install(url = "http://127.0.0.1:9/app/") {
  if (w) return w;
  w = new JSDOM(PAGE, { url, pretendToBeVisual: true }).window;
  for (const k of ["window", "document", "Node", "Element", "HTMLElement", "DocumentFragment", "Text", "Comment", "SVGElement", "MutationObserver", "Event", "MouseEvent"]) globalThis[k] = w[k] ?? w;
  return w;
}
const load = async () => {
  install("http://127.0.0.1:9/app/c/dvedat2s9");
  return import(new URL("../dist/view/chat.js", import.meta.url).href);
};
// Under CI, where the oracle is always installed first, a missing jsdom
// fails these tests, so they never pass there unrun.
const skip = (t) => {
  if (JSDOM) return false;
  const why = "the oracle's jsdom is not installed here (npm ci --ignore-scripts in prototype/oracle)";
  if (process.env.CI) assert.fail(why + ", and under CI these tests must run");
  t.skip(why);
  return true;
};

/** A source that answers from a list, and keeps what it was asked. */
function scripted(answers) {
  const asked = [];
  const source = {
    asked,
    request: async (method, path, body) => {
      asked.push({ method, path, body: body === undefined ? undefined : JSON.parse(body) });
      const a = answers.shift();
      return typeof a === "function" ? a(method, path) : a;
    },
    get: (path) => source.request("GET", path),
  };
  return source;
}

test("a line of a kind the view does not know is a turn of the helper's", async (t) => {
  if (skip(t)) return;
  const { kindOf } = await load();
  assert.equal(kindOf("person"), "person");
  assert.equal(kindOf("note"), "note");
  for (const who of ["helper", "status", "card", "", "plugin-turn"]) assert.equal(kindOf(who), "helper", who);
});

test("mentions are split from the text: tickets, chats, and a command only at the start", async (t) => {
  if (skip(t)) return;
  const { refParts } = await load();
  assert.deepEqual(refParts("/check now #427 and Lillukka#dk4m6de2h, not #hello1234", true), [
    { kind: "cmd", text: "/check" },
    { kind: "text", text: " now " },
    { kind: "ticket", n: 427, text: "#427" },
    { kind: "text", text: " and " },
    { kind: "chat", cid: "dk4m6de2h", text: "Lillukka#dk4m6de2h" },
    { kind: "text", text: ", not #hello1234" },
  ]);
  assert.deepEqual(refParts("/check", false), [{ kind: "text", text: "/check" }], "a command is marked only where the message starts");
  assert.deepEqual(refParts("#123456789", false), [{ kind: "text", text: "#123456789" }], "a chat id has a letter");
});

test("a stale version is sent once more, with the version the annex names", async (t) => {
  if (skip(t)) return;
  const { sendSay } = await load();
  const line = { seq: 4, who: "person", text: "Hi" };
  const source = scripted([
    { ok: false, status: 409, body: { error: "The chat changed.", stale: true, version: 7 } },
    { ok: true, status: 202, body: { line, version: 8 } },
  ]);
  const r = await sendSay(source, "dk4m6de2h", "Hi", 5);
  assert.deepEqual(r, { ok: true, line, version: 8, said: "" });
  assert.deepEqual(source.asked.map((a) => [a.path, a.body.version]), [["/chats/dk4m6de2h/say", 5], ["/chats/dk4m6de2h/say", 7]]);
  assert.deepEqual(source.asked[0].body, { text: "Hi", files: [], version: 5 });
});

test("stale twice is refused in the annex's words, and sent no third time", async (t) => {
  if (skip(t)) return;
  const { sendSay } = await load();
  const stale = { ok: false, status: 409, body: { error: "The chat changed. Read it again.", stale: true, version: 9 } };
  const source = scripted([stale, stale, stale]);
  const r = await sendSay(source, "dk4m6de2h", "Hi", 5);
  assert.equal(r.ok, false);
  assert.equal(r.said, "The chat changed. Read it again.");
  assert.equal(source.asked.length, 2);
});

test("a call never made or never answered is said as unread, never as sent", async (t) => {
  if (skip(t)) return;
  const { sendSay, refusal } = await load();
  const r = await sendSay(scripted([{ ok: false, status: 0, body: null }]), "dk4m6de2h", "Hi", 5);
  assert.deepEqual(r, { ok: false, line: null, version: null, said: "Cannot read the factory now." });
  assert.equal(refusal({ ok: false, status: 0, body: { error: "anything" } }), "Cannot read the factory now.", "status 0 carries no words of the annex's");
  assert.equal(refusal({ ok: false, status: 429, body: { error: "Too many messages." } }), "Too many messages.");
  assert.equal(refusal({ ok: false, status: 502, body: null }), "Cannot read the factory now.");
});

test("the day mark: today, yesterday, then the date", async (t) => {
  if (skip(t)) return;
  const { dayOf } = await load();
  const now = new Date(2026, 11, 9, 15, 0).getTime();
  assert.equal(dayOf(new Date(2026, 11, 9, 1, 0).getTime(), now), "Today");
  assert.equal(dayOf(new Date(2026, 11, 8, 23, 0).getTime(), now), "Yesterday");
  assert.equal(dayOf(new Date(2026, 11, 1, 12, 0).getTime() / 1000, now), "1 December", "seconds read as a time too");
});

test("the hello offers the next release's start only once the releases are read", async (t) => {
  if (skip(t)) return;
  const { startsOf } = await load();
  assert.deepEqual(startsOf(null).map((x) => x.title), ["Start a new ticket", "What needs me?"]);
  assert.deepEqual(startsOf("0.9").map((x) => [x.cls, x.title]), [["obeya-s-plan", "Start a new ticket"], ["obeya-s-stop", "What needs me?"], ["obeya-s-build", "How is 0.9 going?"]]);
});

test("a chat with a line of an unknown kind draws it as its text, and nothing of its blocks", async (t) => {
  if (skip(t)) return;
  const { mountChat } = await load();
  const said = "Open tickets by stage: 3 in line, 2 being built, 2 in review.";
  const chat = { cid: "dvedat2s9", helper: "Voikukka", title: "Can tickets have due dates?", kind: "wizard", ticket: null, version: 4 };
  const lines = [
    { seq: 1, at: 1, who: "person", text: "Can tickets have due dates?" },
    { seq: 2, at: 1, who: "helper", text: "Not yet." },
    { seq: 3, at: 1, who: "card", text: said, blocks: [{ type: "table", rows: [["In line", 3]] }] },
  ];
  const source = scripted([]);
  source.request = async (method, path) => (path === "/chats/dvedat2s9" ? { ok: true, status: 200, body: { chat, lines, busy: false } } : { ok: false, status: 404, body: null });
  mountChat({ document: w.document, store: { state: { login: "alice", phase: "ready", needs: [] }, actions: { patch() {} } }, source, toast() {}, confirm: async () => false });
  const d = w.document;
  for (let i = 0; i < 50 && d.querySelectorAll("#obeya-stream .obeya-msg").length < 3; i++) await new Promise((r) => setTimeout(r, 10));
  const turns = [...d.querySelectorAll("#obeya-stream .obeya-say.obeya-bot")];
  const card = turns.find((x) => x.textContent.includes(said));
  assert.ok(card, "the line is a turn of the helper's");
  assert.equal(card.querySelector(".obeya-md").textContent.trim(), said);
  assert.equal(card.querySelector("table"), null);
  assert.equal(d.querySelectorAll("#obeya-stream .obeya-msg").length, 3);
  assert.equal(d.querySelector("#obeya-stream .obeya-hello"), null, "a chat of its own has no hello");
});
