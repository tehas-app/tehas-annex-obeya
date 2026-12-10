// The chat under a window, where the annex refuses or is slow: a chat the
// annex stops answering while it works is no longer shown as working, a
// refused choice can be made again, and two messages sent at once in a
// new chat go to one chat. The window is the oracle's jsdom, installed
// with the oracle (npm ci --ignore-scripts in prototype/oracle). Under CI
// a missing jsdom fails these tests; on a checkout of one's own without
// the oracle they say so and stay aside.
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
<div id="obeya-stream"></div><div id="obeya-thinking" hidden>One moment</div></body></html>`;

let w = null;
/** The chat's module under one window, moved to `path` first. @param {string} path */
async function at(path) {
  if (!w) {
    w = new JSDOM(PAGE, { url: "http://127.0.0.1:9/app/", pretendToBeVisual: true }).window;
    for (const k of ["window", "document", "Node", "Element", "HTMLElement", "DocumentFragment", "Text", "Comment", "SVGElement", "MutationObserver", "Event", "MouseEvent"]) globalThis[k] = w[k] ?? w;
  }
  w.history.replaceState(null, "", path);
  return import(new URL("../dist/view/chat.js", import.meta.url).href);
}

const tick = (ms = 10) => new Promise((r) => setTimeout(r, ms));

/** A source answered by `fn(method, path, body)`, keeping what it was asked; anything unanswered is a 404. */
function sourceBy(fn) {
  const asked = [];
  const source = {
    asked,
    request: async (method, path, body) => {
      asked.push(method + " " + path);
      const a = await fn(method, path, body === undefined ? undefined : JSON.parse(body));
      // A copy, as a network answer is: the chat may change what it holds.
      return a ? structuredClone(a) : { ok: false, status: 404, body: null };
    },
    get: (path) => source.request("GET", path),
  };
  return source;
}

/** Mounts the chat with `source`; the toasts and the room's writes are kept. */
function mount(mod, source) {
  const toasts = [];
  const patches = [];
  mod.mountChat({ document: w.document, store: { state: { login: "alice", phase: "ready", needs: [] }, actions: { patch: (p) => patches.push(p) } }, source, toast: (x) => toasts.push(x), confirm: async () => false });
  return { toasts, patches };
}

const CHAT = { cid: "dvedat2s9", helper: "Voikukka", title: "Due dates", kind: "wizard", ticket: null, version: 4 };

for (const [status, body, said] of [
  [502, null, "Cannot read the factory now."],
  [404, { error: "That chat is gone." }, "That chat is gone."],
]) {
  test("a busy chat the annex refuses with " + status + " is no longer shown as working, and it says so", async (t) => {
    if (!windowOr(t)) return;
    const mod = await at("/app/c/dvedat2s9");
    let reads = 0;
    const source = sourceBy((m, p) => {
      if (m === "GET" && p === "/chats/dvedat2s9") {
        reads++;
        return reads === 1 ? { ok: true, status: 200, body: { chat: CHAT, lines: [{ seq: 1, at: 1, who: "person", text: "Hi" }], busy: true } } : { ok: false, status, body };
      }
    });
    const { toasts } = mount(mod, source);
    const thinking = w.document.getElementById("obeya-thinking");
    for (let i = 0; i < 50 && thinking.hidden; i++) await tick();
    assert.equal(thinking.hidden, false, "shown while the annex says it works");
    for (let i = 0; i < 150 && !thinking.hidden; i++) await tick();
    assert.equal(thinking.hidden, true, "not shown once the chat cannot be read");
    assert.equal(mod.useChat().state.busy, false);
    assert.deepEqual(mod.useChat().state.busyCids, []);
    assert.ok(toasts.includes(said), "it says why: " + JSON.stringify(toasts));
    assert.ok(source.asked.filter((x) => x === "GET /state").length >= 2, "the needs are read again");
  });
}

test("a choice the annex refuses can be made again", async (t) => {
  if (!windowOr(t)) return;
  const mod = await at("/app/c/dvedat2s9");
  const lines = [{ seq: 1, at: 1, who: "helper", text: "Pick one", choices: { offer: false, items: [{ id: "a", label: "An idea" }, { id: "b", label: "A problem", enabled: false }, { id: "c", label: "Not sure" }] } }];
  const source = sourceBy((m, p) => {
    if (m === "GET" && p === "/chats/dvedat2s9") return { ok: true, status: 200, body: { chat: CHAT, lines, busy: false } };
    if (p.endsWith("/choose")) return { ok: false, status: 409, body: { error: "The chat changed.", stale: true, version: 5 } };
  });
  const { toasts } = mount(mod, source);
  for (let i = 0; i < 50 && !w.document.querySelector(".obeya-choice"); i++) await tick();
  w.document.querySelector(".obeya-choice").click();
  await tick(100);
  assert.deepEqual(toasts, ["The chat changed."]);
  assert.deepEqual([...w.document.querySelectorAll(".obeya-choice")].map((x) => x.disabled), [false, true, false], "pressable again, as the line offers them");
  w.document.querySelectorAll(".obeya-choice")[2].click();
  await tick(100);
  assert.equal(source.asked.filter((x) => x.endsWith("/choose")).length, 2, "the second press is sent");
});

test("two messages sent at once in a new chat go to one chat, the one on screen", async (t) => {
  if (!windowOr(t)) return;
  const mod = await at("/app/");
  const made = ["aaaaaaaa2", "bbbbbbbb3"];
  const source = sourceBy(async (m, p, body) => {
    if (m === "POST" && p === "/chats") {
      await tick(30);
      return { ok: true, status: 201, body: { chat: { ...CHAT, cid: made.shift(), version: 1 } } };
    }
    if (m === "POST" && p.endsWith("/say")) return { ok: true, status: 202, body: { line: { seq: body.text === "first words" ? 1 : 2, at: 1, who: "person", text: body.text }, version: 2 } };
    if (m === "GET" && p.startsWith("/chats/")) return { ok: true, status: 200, body: { chat: { ...CHAT, cid: p.slice(7) }, lines: [], busy: false } };
  });
  mount(mod, source);
  await tick();
  const r = await Promise.all([mod.say("first words"), mod.say("second words")]);
  assert.deepEqual(r.map((x) => x.ok), [true, true]);
  assert.equal(source.asked.filter((x) => x === "POST /chats").length, 1, "one new chat is made");
  assert.deepEqual(source.asked.filter((x) => x.endsWith("/say")), ["POST /chats/aaaaaaaa2/say", "POST /chats/aaaaaaaa2/say"]);
  assert.equal(w.location.pathname, "/app/c/aaaaaaaa2");
  const mine = [...w.document.querySelectorAll("#obeya-stream .obeya-msg.obeya-me")].map((x) => x.querySelector(".obeya-md").textContent.trim());
  assert.deepEqual(mine, ["first words", "second words"], "both are in the chat on screen");
});

test("a message in a ticket's chat that could not be read is never sent to a new chat", async (t) => {
  if (!windowOr(t)) return;
  const mod = await at("/app/t/429");
  const source = sourceBy((m, p) => (m === "GET" && p === "/t/429" ? { ok: false, status: 0, body: null } : undefined));
  mount(mod, source);
  await tick(30);
  const r = await mod.say("How is it going?");
  assert.deepEqual(r, { ok: false, said: "Cannot read the factory now." });
  assert.ok(!source.asked.some((x) => x.startsWith("POST /chats")), "no chat is made and nothing is sent: " + JSON.stringify(source.asked));
  assert.equal(w.location.pathname, "/app/t/429");
});

test("a message in a ticket's chat still being read waits for it and goes there", async (t) => {
  if (!windowOr(t)) return;
  const mod = await at("/app/t/429");
  const chat = { ...CHAT, cid: "tq4m6de2h", kind: "ticket", ticket: 429 };
  const source = sourceBy(async (m, p, body) => {
    if (m === "GET" && p === "/t/429") {
      await tick(40);
      return { ok: true, status: 200, body: { chat, lines: [], busy: false } };
    }
    if (m === "POST" && p.endsWith("/say")) return { ok: true, status: 202, body: { line: { seq: 1, at: 1, who: "person", text: body.text }, version: 5 } };
  });
  mount(mod, source);
  await tick();
  const r = await mod.say("How is it going?");
  assert.equal(r.ok, true);
  assert.ok(!source.asked.includes("POST /chats"), "no new chat is made");
  assert.ok(source.asked.includes("POST /chats/tq4m6de2h/say"));
  assert.equal(w.location.pathname, "/app/t/429");
});

test("a chat id the annex gives is one part of the path, never a route of its own", async (t) => {
  if (!windowOr(t)) return;
  const mod = await at("/app/t/429");
  const chat = { ...CHAT, cid: "x/press?y=1", kind: "ticket", ticket: 429, unread: "1" };
  const lines = [{ seq: 1, at: 1, who: "helper", text: "Pick", choices: { offer: false, items: [{ id: "a", label: "A" }] } }];
  const source = sourceBy((m, p) => (m === "GET" && p === "/t/429" ? { ok: true, status: 200, body: { chat, lines, busy: false } } : undefined));
  mount(mod, source);
  for (let i = 0; i < 50 && !w.document.querySelector(".obeya-choice"); i++) await tick();
  w.document.querySelector(".obeya-choice").click();
  await tick(50);
  const paths = source.asked.filter((x) => x.includes("/chats/"));
  assert.ok(paths.length >= 2, JSON.stringify(paths));
  for (const x of paths) assert.match(x, /^(GET|POST) \/chats\/x%2Fpress%3Fy%3D1(\/(read|choose))?$/);
});

test("lines with no number, or the same one, are each drawn", async (t) => {
  if (!windowOr(t)) return;
  const mod = await at("/app/c/dvedat2s9");
  const lines = [
    { at: 1, who: "helper", text: "Same words" },
    { at: 1, who: "helper", text: "Same words" },
    { seq: 3, at: 1, who: "person", text: "Twice" },
    { seq: 3, at: 1, who: "person", text: "Twice" },
  ];
  const source = sourceBy((m, p) => (m === "GET" && p === "/chats/dvedat2s9" ? { ok: true, status: 200, body: { chat: CHAT, lines, busy: false } } : undefined));
  mount(mod, source);
  for (let i = 0; i < 50 && !w.document.querySelector("#obeya-stream .obeya-me"); i++) await tick();
  assert.equal(w.document.querySelectorAll("#obeya-stream .obeya-say.obeya-bot").length, 2);
  assert.equal(w.document.querySelectorAll("#obeya-stream .obeya-msg.obeya-me").length, 2);
});

test("a note is drawn as its plain text, as the prototype draws it", async (t) => {
  if (!windowOr(t)) return;
  const mod = await at("/app/c/dvedat2s9");
  const said = "Alice renamed snake_case_words to *thing* and **this**";
  const lines = [{ seq: 1, at: 1, who: "note", text: said }];
  const source = sourceBy((m, p) => (m === "GET" && p === "/chats/dvedat2s9" ? { ok: true, status: 200, body: { chat: CHAT, lines, busy: false } } : undefined));
  mount(mod, source);
  for (let i = 0; i < 50 && !w.document.querySelector("#obeya-stream .obeya-note"); i++) await tick();
  const n = w.document.querySelector("#obeya-stream .obeya-note");
  assert.equal(n.textContent, said);
  assert.equal(n.querySelector("em, strong"), null);
});

test("the chat's state is in its page store: the chat, its lines, what waits to be sent, and the commands", async (t) => {
  if (!windowOr(t)) return;
  const mod = await at("/app/c/dvedat2s9");
  const lines = [{ seq: 1, at: 1, who: "person", text: "Hi" }, { seq: 2, at: 1, who: "helper", text: "Hello" }];
  const commands = [{ name: "status", text: "How the next release is going", builtin: true }];
  const chats = [CHAT];
  let answer = null;
  const source = sourceBy((m, p) => {
    if (m === "GET" && p === "/chats/dvedat2s9") return { ok: true, status: 200, body: { chat: CHAT, lines, busy: false } };
    if (m === "GET" && p === "/state") return { ok: true, status: 200, body: { login: "alice", chats, commands, needs: [] } };
    if (m === "GET" && p === "/tickets") return { ok: true, status: 200, body: { tickets: [{ n: 427, title: "Wizard keeps answers" }] } };
    if (m === "POST" && p.endsWith("/say")) return new Promise((r) => (answer = r));
  });
  mount(mod, source);
  const s = mod.useChat().state;
  for (let i = 0; i < 50 && !(s.lines && s.lines.length && s.commands && s.commands.length); i++) await tick();
  assert.equal(s.chat && s.chat.cid, "dvedat2s9");
  assert.equal(s.chat.version, 4);
  assert.deepEqual(s.lines.map((l) => l.text), ["Hi", "Hello"]);
  assert.deepEqual(s.commands.map((c) => c.name), ["status"]);
  assert.deepEqual(s.chats.map((c) => c.cid), ["dvedat2s9"]);
  assert.deepEqual(s.tickets.map((x) => x.n), [427]);
  assert.equal(s.login, "alice");
  const sent = mod.say("And now?");
  await tick();
  assert.deepEqual(s.pending.map((p) => p.text), ["And now?"], "a message waiting to be sent");
  answer({ ok: true, status: 202, body: { line: { seq: 3, at: 1, who: "person", text: "And now?" }, version: 6 } });
  await sent;
  await tick();
  assert.deepEqual(s.pending, []);
  assert.equal(s.chat.version, 6);
  assert.deepEqual(s.lines.map((l) => l.seq), [1, 2, 3]);
});

/** An annex that checks a message's version as the annex's store does: a stale one is refused with the version it holds. */
function versionedAnnex(start = 1) {
  let version = start;
  let seq = 0;
  const made = ["aaaaaaaa2", "bbbbbbbb3", "cccccccc4"];
  const said = [];
  const source = sourceBy(async (m, p, body) => {
    if (m === "POST" && p === "/chats") {
      await tick(30);
      return { ok: true, status: 201, body: { chat: { ...CHAT, cid: made.shift(), version } } };
    }
    if (m === "POST" && p.endsWith("/say")) {
      await tick(5);
      if (body.version !== version) return { ok: false, status: 409, body: { error: "The chat changed.", stale: true, version } };
      version++;
      said.push(body.text);
      return { ok: true, status: 202, body: { line: { seq: ++seq, at: 1, who: "person", text: body.text }, version } };
    }
    if (m === "GET" && p.startsWith("/chats/")) return { ok: true, status: 200, body: { chat: { ...CHAT, cid: decodeURIComponent(p.slice(7)), version }, lines: [], busy: false } };
  });
  source.said = said;
  return source;
}

test("three messages sent at once in a new chat all go, in the order sent, to an annex that checks versions", async (t) => {
  if (!windowOr(t)) return;
  const mod = await at("/app/");
  const source = versionedAnnex();
  mount(mod, source);
  await tick();
  const r = await Promise.all([mod.say("one"), mod.say("two"), mod.say("three")]);
  assert.deepEqual(r.map((x) => x.ok), [true, true, true], JSON.stringify(r));
  assert.equal(source.asked.filter((x) => x === "POST /chats").length, 1, "one chat");
  assert.deepEqual(source.said, ["one", "two", "three"]);
});

test("a third message sent after the new chat is made but before the first is answered also goes", async (t) => {
  if (!windowOr(t)) return;
  const mod = await at("/app/");
  const source = versionedAnnex();
  mount(mod, source);
  await tick();
  const first = [mod.say("one"), mod.say("two")];
  await tick(32);
  const r = await Promise.all([...first, mod.say("three")]);
  assert.deepEqual(r.map((x) => x.ok), [true, true, true], JSON.stringify(r));
  assert.deepEqual(source.said, ["one", "two", "three"]);
});

test("three messages sent at once in a chat already open all go to an annex that checks versions", async (t) => {
  if (!windowOr(t)) return;
  const mod = await at("/app/c/dvedat2s9");
  const source = versionedAnnex(4);
  mount(mod, source);
  for (let i = 0; i < 50 && !(mod.useChat().state.chat); i++) await tick();
  const r = await Promise.all([mod.say("one"), mod.say("two"), mod.say("three")]);
  assert.deepEqual(r.map((x) => x.ok), [true, true, true], JSON.stringify(r));
  assert.deepEqual(source.said, ["one", "two", "three"]);
});

test("a message sent in a fresh new chat, after leaving one still being made, goes to the new chat on screen", async (t) => {
  if (!windowOr(t)) return;
  const mod = await at("/app/");
  const made = ["aaaaaaaa2", "bbbbbbbb3"];
  const source = sourceBy(async (m, p, body) => {
    if (m === "POST" && p === "/chats") {
      await tick(60);
      return { ok: true, status: 201, body: { chat: { ...CHAT, cid: made.shift(), version: 1 } } };
    }
    if (m === "POST" && p.endsWith("/say")) return { ok: true, status: 202, body: { line: { seq: 1, at: 1, who: "person", text: body.text }, version: 2 } };
    if (m === "GET" && p.startsWith("/chats/")) return { ok: true, status: 200, body: { chat: { ...CHAT, cid: decodeURIComponent(p.slice(7)) }, lines: [], busy: false } };
  });
  mount(mod, source);
  await tick();
  const one = mod.say("first words");
  await tick(5);
  await mod.openChat({ cid: "dvedat2s9" });
  await mod.openChat(null);
  const r = await Promise.all([one, mod.say("second words")]);
  assert.deepEqual(r[1], { ok: true, said: "" });
  assert.deepEqual(source.asked.filter((x) => x.endsWith("/say")), ["POST /chats/bbbbbbbb3/say"], "only the second goes, to the chat on screen");
  assert.equal(w.location.pathname, "/app/c/bbbbbbbb3");
  const mine = [...w.document.querySelectorAll("#obeya-stream .obeya-msg.obeya-me")].map((x) => x.querySelector(".obeya-md").textContent.trim());
  assert.deepEqual(mine, ["second words"]);
});

test("a message whose new chat is left while it is made is not sent, and is not called sent", async (t) => {
  if (!windowOr(t)) return;
  const mod = await at("/app/");
  const source = sourceBy(async (m, p) => {
    if (m === "POST" && p === "/chats") {
      await tick(40);
      return { ok: true, status: 201, body: { chat: { ...CHAT, cid: "aaaaaaaa2", version: 1 } } };
    }
    if (m === "GET" && p.startsWith("/chats/")) return { ok: true, status: 200, body: { chat: CHAT, lines: [], busy: false } };
  });
  mount(mod, source);
  await tick();
  const one = mod.say("first words");
  await tick(5);
  void mod.openChat({ cid: "dvedat2s9" });
  assert.deepEqual(await one, { ok: false, said: "" });
  assert.ok(!source.asked.some((x) => x.endsWith("/say")), JSON.stringify(source.asked));
});

/** A chat whose one line offers a press, the press answered by `answer`. */
function pressAnnex(answer) {
  let version = 4;
  let acted = 0;
  const lines = [{ seq: 1, at: 1, who: "helper", text: "Ready to build.", press: { label: "Build it" } }];
  const source = sourceBy((m, p, body) => {
    if (m === "GET" && p === "/chats/dvedat2s9") return { ok: true, status: 200, body: { chat: { ...CHAT, version }, lines, busy: false } };
    if (m === "POST" && p.endsWith("/press")) {
      if (body.version !== version) return { ok: false, status: 409, body: { error: "The chat changed.", stale: true, version } };
      const a = answer(++source.presses);
      if (a.status !== 0 && a.status < 400) return a;
      if (a.acts) {
        acted++;
        version++;
      }
      return a;
    }
  });
  source.presses = 0;
  source.acted = () => acted;
  return source;
}

test("a press whose answer is lost stays pressed and is never sent twice", async (t) => {
  if (!windowOr(t)) return;
  const mod = await at("/app/c/dvedat2s9");
  const source = pressAnnex(() => ({ ok: false, status: 0, body: null, acts: true }));
  const { toasts } = mount(mod, source);
  for (let i = 0; i < 50 && !w.document.querySelector(".obeya-choice"); i++) await tick();
  w.document.querySelector(".obeya-choice").click();
  await tick(100);
  assert.equal(w.document.querySelector(".obeya-choice").disabled, true, "still greyed: the annex may have acted");
  assert.deepEqual(toasts, ["Cannot read the factory now."]);
  w.document.querySelector(".obeya-choice").click();
  await tick(100);
  assert.equal(source.presses, 1, "one press sent");
});

test("a press the annex refuses can be pressed again", async (t) => {
  if (!windowOr(t)) return;
  const mod = await at("/app/c/dvedat2s9");
  const source = pressAnnex(() => ({ ok: false, status: 422, body: { error: "Not now." } }));
  const { toasts } = mount(mod, source);
  for (let i = 0; i < 50 && !w.document.querySelector(".obeya-choice"); i++) await tick();
  w.document.querySelector(".obeya-choice").click();
  await tick(100);
  assert.deepEqual(toasts, ["Not now."]);
  assert.equal(w.document.querySelector(".obeya-choice").disabled, false);
  w.document.querySelector(".obeya-choice").click();
  await tick(100);
  assert.equal(source.presses, 2);
});

test("a choice that names a place that is not a chat id is not followed", async (t) => {
  if (!windowOr(t)) return;
  const mod = await at("/app/c/dvedat2s9");
  const lines = [{ seq: 1, at: 1, who: "helper", text: "Pick", choices: { offer: false, items: [{ id: "a", label: "A" }] } }];
  const source = sourceBy((m, p) => {
    if (m === "GET" && p === "/chats/dvedat2s9") return { ok: true, status: 200, body: { chat: CHAT, lines, busy: false } };
    if (p.endsWith("/choose")) return { ok: true, status: 200, body: { version: 5, go: { cid: "../t/1" } } };
  });
  mount(mod, source);
  for (let i = 0; i < 50 && !w.document.querySelector(".obeya-choice"); i++) await tick();
  w.document.querySelector(".obeya-choice").click();
  await tick(50);
  assert.equal(w.location.pathname, "/app/c/dvedat2s9");
  assert.equal(mod.useChat().state.chat.version, 5, "the version the annex gave is in the store");
});

const OTHER = { ...CHAT, cid: "qqqqqqqq7", title: "Other", version: 1 };

test("a press whose answer is lost is not offered again after going to another chat and back", async (t) => {
  if (!windowOr(t)) return;
  const mod = await at("/app/c/dvedat2s9");
  let version = 4;
  let presses = 0;
  let acted = 0;
  const lines = [{ seq: 1, at: 1, who: "helper", text: "Ready to build.", press: { label: "Build it" } }];
  const source = sourceBy((m, p, body) => {
    if (m === "GET" && p === "/chats/dvedat2s9") return { ok: true, status: 200, body: { chat: { ...CHAT, version }, lines, busy: false } };
    if (m === "GET" && p === "/chats/qqqqqqqq7") return { ok: true, status: 200, body: { chat: OTHER, lines: [], busy: false } };
    if (m === "POST" && p.endsWith("/press")) {
      presses++;
      if (body.version !== version) return { ok: false, status: 409, body: { error: "The chat changed.", stale: true, version } };
      acted++;
      version++;
      return presses === 1 ? { ok: false, status: 0, body: null } : { ok: true, status: 200, body: { version, said: "" } };
    }
  });
  mount(mod, source);
  for (let i = 0; i < 50 && !w.document.querySelector(".obeya-choice"); i++) await tick();
  w.document.querySelector(".obeya-choice").click();
  await tick(100);
  await mod.openChat({ cid: "qqqqqqqq7" });
  await mod.openChat({ cid: "dvedat2s9" });
  await tick(50);
  const b = w.document.querySelector(".obeya-choice");
  assert.equal(b.disabled, true, "still greyed on return: the annex may have acted");
  b.click();
  await tick(100);
  assert.equal(acted, 1, "a press is never sent twice");
});

test("a message in one chat does not wait on a send that hangs in another", async (t) => {
  if (!windowOr(t)) return;
  const mod = await at("/app/c/dvedat2s9");
  const source = sourceBy(async (m, p, body) => {
    if (m === "GET" && p === "/chats/dvedat2s9") return { ok: true, status: 200, body: { chat: CHAT, lines: [], busy: false } };
    if (m === "GET" && p === "/chats/qqqqqqqq7") return { ok: true, status: 200, body: { chat: OTHER, lines: [], busy: false } };
    if (m === "POST" && p === "/chats/dvedat2s9/say") {
      await tick(1500);
      return { ok: false, status: 0, body: null };
    }
    if (m === "POST" && p === "/chats/qqqqqqqq7/say") return { ok: true, status: 202, body: { line: { seq: 1, at: 1, who: "person", text: body.text }, version: 2 } };
  });
  mount(mod, source);
  for (let i = 0; i < 50 && !mod.useChat().state.chat; i++) await tick();
  const one = mod.say("into the slow chat");
  await tick(20);
  await mod.openChat({ cid: "qqqqqqqq7" });
  const t0 = Date.now();
  const two = await mod.say("into the other chat");
  const ms = Date.now() - t0;
  await one;
  assert.deepEqual(two, { ok: true, said: "" });
  assert.ok(ms < 500, "the other chat's message took " + ms + " ms");
});

/**
 * A chat whose one line offers a press. The first press is answered after
 * `ms` by `first` (status 0 for a lost answer); a later press is taken.
 * The annex acts on a press whose version is current, so `acted` counts
 * what a second press would really do. `grow` adds a field to the line
 * after the first press, as an annex may on a read.
 */
function slowPressAnnex(first, ms, grow = false) {
  const s = { version: 4, presses: 0, acted: 0 };
  let line = { seq: 1, at: 1, who: "helper", text: "Ready to build.", press: { label: "Build it" } };
  s.source = sourceBy(async (m, p, body) => {
    if (m === "GET" && p === "/chats/dvedat2s9") return { ok: true, status: 200, body: { chat: { ...CHAT, version: s.version }, lines: [line], busy: false } };
    if (m === "GET" && p === "/chats/qqqqqqqq7") return { ok: true, status: 200, body: { chat: OTHER, lines: [], busy: false } };
    if (m === "POST" && p.endsWith("/press")) {
      s.presses++;
      if (body.version !== s.version) return { ok: false, status: 409, body: { error: "The chat changed.", stale: true, version: s.version } };
      if (s.presses === 1) {
        if (first.status !== 422) {
          s.acted++;
          s.version++;
          if (grow) line = { ...line, read: 1 };
        }
        await tick(ms);
        return first.status === 200 ? { ...first, body: { version: s.version, said: "" } } : first;
      }
      s.acted++;
      s.version++;
      return { ok: true, status: 200, body: { version: s.version, said: "" } };
    }
  });
  return s;
}

/** Presses once, goes to another chat and back after `away` ms, and tries to press again after `again` ms. */
async function pressAwayAndBack(mod, s, away, again) {
  mount(mod, s.source);
  for (let i = 0; i < 50 && !w.document.querySelector(".obeya-choice"); i++) await tick();
  w.document.querySelector(".obeya-choice").click();
  await tick(away);
  await mod.openChat({ cid: "qqqqqqqq7" });
  await mod.openChat({ cid: "dvedat2s9" });
  await tick(again);
  const b = w.document.querySelector(".obeya-choice");
  const greyed = b.disabled;
  b.click();
  await tick(100);
  return greyed;
}

for (const [name, first] of [
  ["lost", { ok: false, status: 0, body: null }],
  ["taken", { ok: true, status: 200 }],
]) {
  test(`a press still awaiting its answer (${name} 800 ms later) is greyed after going to another chat and back, and is never sent twice`, async (t) => {
    if (!windowOr(t)) return;
    const mod = await at("/app/c/dvedat2s9");
    const s = slowPressAnnex(first, 800);
    const greyed = await pressAwayAndBack(mod, s, 50, 50);
    await tick(900);
    assert.equal(greyed, true, "greyed on return while the first press is awaited");
    assert.equal(s.acted, 1, "the annex acts on one press only");
    assert.equal(w.document.querySelector(".obeya-choice").disabled, true, "still greyed once the answer is in");
  });
}

test("a press the annex took is greyed after going to another chat and back", async (t) => {
  if (!windowOr(t)) return;
  const mod = await at("/app/c/dvedat2s9");
  const s = slowPressAnnex({ ok: true, status: 200 }, 0);
  const greyed = await pressAwayAndBack(mod, s, 100, 50);
  assert.equal(greyed, true);
  assert.equal(s.acted, 1);
});

test("a press whose line gains a field on a read is still greyed after going away and back", async (t) => {
  if (!windowOr(t)) return;
  const mod = await at("/app/c/dvedat2s9");
  const s = slowPressAnnex({ ok: false, status: 0, body: null }, 0, true);
  const greyed = await pressAwayAndBack(mod, s, 100, 50);
  assert.equal(greyed, true);
  assert.equal(s.acted, 1);
});

test("a press refused 300 ms later, after going away and back, is offered again", async (t) => {
  if (!windowOr(t)) return;
  const mod = await at("/app/c/dvedat2s9");
  const s = slowPressAnnex({ ok: false, status: 422, body: { error: "Not now." } }, 300);
  mount(mod, s.source);
  for (let i = 0; i < 50 && !w.document.querySelector(".obeya-choice"); i++) await tick();
  w.document.querySelector(".obeya-choice").click();
  await tick(50);
  await mod.openChat({ cid: "qqqqqqqq7" });
  await mod.openChat({ cid: "dvedat2s9" });
  await tick(400);
  const b = w.document.querySelector(".obeya-choice");
  assert.equal(b.disabled, false, "the annex did not act, so the press is offered again");
  b.click();
  await tick(100);
  assert.equal(s.presses, 2);
  assert.equal(s.acted, 1);
});

for (const status of [502, 504]) {
  test(`a press answered ${status} after the annex acted stays greyed, after going away and back, and is never sent twice`, async (t) => {
    if (!windowOr(t)) return;
    const mod = await at("/app/c/dvedat2s9");
    const s = slowPressAnnex({ ok: false, status, body: { error: "The factory did not say in time." } }, 300);
    const greyed = await pressAwayAndBack(mod, s, 400, 50);
    assert.equal(greyed, true, "the annex may have acted, so the press is not offered again");
    assert.equal(s.acted, 1, "the annex acts on one press only");
  });
}

/** An annex whose chat holds `lines`; a press is answered `answer` after `ms`, and counted. */
function linesAnnex(lines, answer, ms = 0) {
  const s = { presses: 0 };
  s.source = sourceBy(async (m, p) => {
    if (m === "GET" && p === "/chats/dvedat2s9") return { ok: true, status: 200, body: { chat: CHAT, lines, busy: false } };
    if (m === "GET" && p === "/chats/qqqqqqqq7") return { ok: true, status: 200, body: { chat: OTHER, lines: [], busy: false } };
    if (m === "POST" && p.endsWith("/press")) {
      s.presses++;
      await tick(ms);
      return answer;
    }
  });
  return s;
}

/** Whether each press on screen is greyed, in order. */
const greys = () => [...w.document.querySelectorAll(".obeya-choice")].map((b) => b.disabled);

/** Goes to another chat and back `times` times. */
async function awayAndBack(mod, times = 1) {
  for (let i = 0; i < times; i++) {
    await mod.openChat({ cid: "qqqqqqqq7" });
    await mod.openChat({ cid: "dvedat2s9" });
  }
  await tick(50);
}

for (const [name, seq] of [["no number", undefined], ["the same number", 7]]) {
  test(`of two lines with ${name} offering the same press, only the one pressed is greyed after going away and back`, async (t) => {
    if (!windowOr(t)) return;
    const mod = await at("/app/c/dvedat2s9");
    const press = { label: "Build it" };
    const s = linesAnnex([{ seq, at: 1, who: "helper", text: "First build.", press }, { seq, at: 1, who: "helper", text: "Second build.", press }], { ok: true, status: 200, body: { version: 5, said: "" } });
    mount(mod, s.source);
    for (let i = 0; i < 50 && greys().length < 2; i++) await tick();
    w.document.querySelectorAll(".obeya-choice")[0].click();
    await tick(100);
    await awayAndBack(mod);
    assert.deepEqual(greys(), [true, false], "the press never sent is offered");
  });
}

test("of two lines with the same number offering different presses, the one pressed stays greyed however often its chat is drawn", async (t) => {
  if (!windowOr(t)) return;
  const mod = await at("/app/c/dvedat2s9");
  const s = linesAnnex([{ seq: 7, at: 1, who: "helper", text: "Ready.", press: { label: "Build it" } }, { seq: 7, at: 1, who: "helper", text: "Also ready.", press: { label: "Ship it" } }], { ok: false, status: 0, body: null });
  mount(mod, s.source);
  for (let i = 0; i < 50 && greys().length < 2; i++) await tick();
  w.document.querySelectorAll(".obeya-choice")[0].click();
  await tick(100);
  await awayAndBack(mod, 2);
  assert.equal(greys()[0], true, "the annex may have acted on it");
  w.document.querySelectorAll(".obeya-choice")[0].click();
  await tick(100);
  assert.equal(s.presses, 1, "never sent twice");
});

test("a refused press on a line keyed by its place is offered again once the refusal comes", async (t) => {
  if (!windowOr(t)) return;
  const mod = await at("/app/c/dvedat2s9");
  const press = { label: "Build it" };
  const s = linesAnnex([{ seq: 7, at: 1, who: "helper", text: "First build.", press }, { seq: 7, at: 1, who: "helper", text: "Second build.", press }], { ok: false, status: 422, body: { error: "Not now." } }, 300);
  mount(mod, s.source);
  for (let i = 0; i < 50 && greys().length < 2; i++) await tick();
  w.document.querySelectorAll(".obeya-choice")[1].click();
  await tick(50);
  await awayAndBack(mod);
  await tick(400);
  assert.deepEqual(greys(), [false, false], "the annex refused it, so it is offered again");
});

// Every answer to a press other than a 4xx may hide an act: the annex's own
// 500 before its version moves and its 502 before the press goes out are
// kept greyed with the rest, since a 502 can also follow a press already
// sent. The note then says why the press is not offered again, never to
// try again soon.
const KEPT = "It is not known whether the press went through, so it is not offered again here.";
const WENT_WRONG = "Something went wrong on Obeya's side. Try again soon.";
const ANNEX_DOWN = "Obeya cannot reach the factory's records just now. Try again soon.";
const MAY_BE_SENT = "The factory did not say in time whether it has the answer. The ticket shows it on its next look.";
for (const [name, answer, said] of [
  ["the annex's 500 before its version moves", { ok: false, status: 500, body: { error: WENT_WRONG } }, KEPT],
  ["the annex's 502 before the press goes out", { ok: false, status: 502, body: { error: ANNEX_DOWN } }, KEPT],
  ["a gateway's 503 with no words", { ok: false, status: 503, body: null }, KEPT],
  ["the annex's 504 that it may be sent", { ok: false, status: 504, body: { error: MAY_BE_SENT } }, MAY_BE_SENT],
  ["a 304 that is not a refusal", { ok: false, status: 304, body: null }, KEPT],
]) {
  test(`a press answered with ${name} stays greyed, says why, and is never sent twice`, async (t) => {
    if (!windowOr(t)) return;
    const mod = await at("/app/c/dvedat2s9");
    const s = linesAnnex([{ seq: 1, at: 1, who: "helper", text: "Ready to build.", press: { label: "Build it" } }], answer);
    const { toasts } = mount(mod, s.source);
    for (let i = 0; i < 50 && !greys().length; i++) await tick();
    w.document.querySelector(".obeya-choice").click();
    await tick(100);
    assert.deepEqual(toasts, [said], "the note says why it is not offered again");
    await awayAndBack(mod);
    assert.deepEqual(greys(), [true], "the annex may have acted");
    w.document.querySelector(".obeya-choice").click();
    await tick(100);
    assert.equal(s.presses, 1, "never sent twice");
  });
}

test("a refusal on one of two lines sharing a number and a press keeps the other's lost press greyed once it stands alone", async (t) => {
  if (!windowOr(t)) return;
  const mod = await at("/app/c/dvedat2s9");
  const press = { label: "Build it" };
  const A = { seq: 7, at: 1, who: "helper", text: "First build.", press };
  const B = { seq: 7, at: 1, who: "helper", text: "Second build.", press };
  const s = { lines: [A, B], presses: 0 };
  s.source = sourceBy(async (m, p) => {
    if (m === "GET" && p === "/chats/dvedat2s9") return { ok: true, status: 200, body: { chat: CHAT, lines: s.lines, busy: false } };
    if (m === "GET" && p === "/chats/qqqqqqqq7") return { ok: true, status: 200, body: { chat: OTHER, lines: [], busy: false } };
    if (m === "POST" && p.endsWith("/press")) {
      s.presses++;
      return s.presses === 1 ? { ok: false, status: 504, body: { error: MAY_BE_SENT } } : { ok: false, status: 409, body: { error: "Not offered." } };
    }
  });
  mount(mod, s.source);
  for (let i = 0; i < 50 && greys().length < 2; i++) await tick();
  w.document.querySelectorAll(".obeya-choice")[0].click();
  await tick(100);
  w.document.querySelectorAll(".obeya-choice")[1].click();
  await tick(100);
  assert.deepEqual(greys(), [true, false], "the refused press is offered again, the lost one is not");
  s.lines = [A];
  await awayAndBack(mod);
  assert.deepEqual(greys(), [true], "the lost press stays greyed once its line stands alone");
  w.document.querySelector(".obeya-choice").click();
  await tick(100);
  assert.equal(s.presses, 2, "the press that may have acted is never sent again");
});
