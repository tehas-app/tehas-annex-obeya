// The box's pure parts: what the autocomplete offers for the text before
// the caret, in what order, and never another person's chat; and what the
// box asks for. Then the box itself under a window: a message the annex
// never answered is given back to the box and said as unread. The view's
// modules load Solid, which wants a document: the oracle's jsdom lends
// one, and where the oracle has not been installed these tests stay aside.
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
<div id="obeya-stream"></div><div id="obeya-thinking" hidden>One moment</div>
<form id="obeya-compose"><div id="obeya-ac" role="listbox" hidden></div><textarea id="obeya-box"></textarea></form></body></html>`;

let w = null;
function install() {
  if (w) return w;
  w = new JSDOM(PAGE, { url: "http://127.0.0.1:9/app/", pretendToBeVisual: true }).window;
  for (const k of ["window", "document", "Node", "Element", "HTMLElement", "DocumentFragment", "Text", "Comment", "SVGElement", "MutationObserver", "Event", "MouseEvent"]) globalThis[k] = w[k] ?? w;
  return w;
}
const load = async (name) => {
  install();
  return import(new URL("../dist/view/" + name + ".js", import.meta.url).href);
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

const FROM = {
  login: "alice",
  here: "sb9x4tk3q",
  commands: [
    { name: "status", text: "How the next release is going", builtin: true },
    { name: "check", text: "Check what merged", by: "bobby", cid: "bq7k4m9x2", shared: true },
    { name: "standup", text: "Summarise", by: "alice", shared: false },
  ],
  chats: [
    { cid: "sb9x4tk3q", helper: "Apila", title: "Search box for tickets", kind: "wizard", ticket: null, version: 1 },
    { cid: "dk4m6de2h", helper: "Lillukka", title: "Dark mode for the dashboard", kind: "epic", ticket: 421, version: 1 },
    { cid: "tb3wu6b6a", helper: "Käenkaali", title: null, kind: "wizard", ticket: null, version: 1 },
  ],
  tickets: [
    { n: 421, title: "Dark mode", says: "Being built" },
    { n: 427, title: "Wizard keeps answers", says: "Being built" },
  ],
};

test("a slash at the start offers the commands, with where each comes from", async (t) => {
  if (skip(t)) return;
  const { suggest } = await load("composer");
  const s = suggest("/ch", FROM);
  assert.deepEqual(s.items.map((x) => [x.label, x.src]), [["/check", "from @bobby"]]);
  assert.deepEqual([s.start, s.end], [0, 3], "the token is the whole text before the caret");
  assert.equal(s.items[0].insert, "/check ");
  assert.equal(suggest("/", FROM).items.length, 3);
  assert.equal(suggest("say /ch", FROM), null, "a slash later in the text is no command");
  assert.equal(suggest("/zz", FROM), null, "nothing to offer is no list");
});

test("a hash offers the person's own chats first, then the tickets, at the caret's token", async (t) => {
  if (skip(t)) return;
  const { suggest } = await load("composer");
  const s = suggest("see #da", FROM);
  assert.deepEqual(s.items.map((x) => x.label), ["Lillukka#dk4m6de2h", "#421"], "a chat by its id, title or helper; a ticket by number or title");
  assert.deepEqual([s.start, s.end], [4, 7]);
  assert.equal(s.items[0].src, "your chat");
  assert.equal(s.items[1].src, "ticket · Being built");
  const all = suggest("#", FROM);
  assert.ok(!all.items.some((x) => x.label.includes("sb9x4tk3q")), "the chat on screen is not offered");
  assert.ok(!all.items.some((x) => x.label.includes("tb3wu6b6a")), "a new chat with no name is not offered");
  assert.deepEqual(all.items.map((x) => x.label), ["Lillukka#dk4m6de2h", "#421", "#427"]);
});

test("another person's chat is never offered, even one a shared command names", async (t) => {
  if (skip(t)) return;
  const { suggest } = await load("composer");
  assert.equal(suggest("see #bq", FROM), null);
  assert.equal(suggest("#bq7k4m9x2", FROM), null);
});

test("the box asks about the ticket of a ticket's chat, and how frozen work goes", async (t) => {
  if (skip(t)) return;
  const { placeholderOf } = await load("composer");
  assert.equal(placeholderOf(null, []), "Tell me what you need, in your own words");
  assert.equal(placeholderOf(427, [{ n: 427, title: "", frozen: false }]), "Ask anything about #427");
  assert.equal(placeholderOf(440, [{ n: 440, title: "", frozen: true }]), "Ask how the work on #440 is going");
});

test("a message the annex never answered goes back to the box, said as unread", async (t) => {
  if (skip(t)) return;
  const { mountChat } = await load("chat");
  const { mountComposer } = await load("composer");
  const notes = [];
  const asked = [];
  const source = {
    request: async (method, path) => {
      asked.push(method + " " + path);
      return { ok: false, status: 0, body: null };
    },
    get: async (path) => source.request("GET", path),
  };
  const ctx = { document: w.document, store: { state: { login: "alice", phase: "ready", needs: [] }, actions: { patch() {} } }, source, toast: (x) => notes.push(x), confirm: async () => false };
  mountChat(ctx);
  mountComposer(ctx);
  const box = w.document.getElementById("obeya-box");
  box.value = "Is it done?";
  w.document.getElementById("obeya-compose").dispatchEvent(new w.Event("submit", { cancelable: true }));
  assert.equal(box.value, "", "the box empties as the message goes");
  await new Promise((r) => setTimeout(r, 50));
  assert.ok(asked.includes("POST /chats"), "a new chat is asked for first");
  assert.equal(box.value, "Is it done?", "the words come back to the box");
  assert.deepEqual(notes, ["Cannot read the factory now."], "and it says the factory cannot be read, never that it was sent");
  assert.equal(w.document.querySelector("#obeya-stream .obeya-msg.obeya-me"), null, "the message shown at once is taken off");
  assert.equal(w.document.getElementById("obeya-thinking").hidden, true, "nothing is said to be thinking");
});
