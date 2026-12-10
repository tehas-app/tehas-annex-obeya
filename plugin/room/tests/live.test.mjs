// The room's live stream (P6, tehas-app/tehas-factory#4517): the view's
// subscribe on its port (src/view/source.ts) and the room's stream that
// follows it (src/view/live.ts). The wire is subscribe {id, path} from the
// view, an event {id, name, data} per event and one end {id, why} from the
// host; tests/stream.test.mjs holds the relay's half. No network, and the
// clock is the test's own.
import { MessageChannel } from "node:worker_threads";
import test from "node:test";
import assert from "node:assert/strict";

const source = await import(new URL("../dist/view/source.js", import.meta.url).href);
const live = await import(new URL("../dist/view/live.js", import.meta.url).href);

/** Waits until `cond` holds, once per turn, to the patience limit. */
async function until(cond, ms = 2000) {
  const end = Date.now() + ms;
  while (!cond() && Date.now() < end) await new Promise((r) => setTimeout(r, 10));
  return cond();
}

/** The view's source on one end of a channel, the test playing the host on the other. */
function wire() {
  const { port1: host, port2: view } = new MessageChannel();
  const asked = [];
  host.onmessage = (e) => asked.push(e.data);
  return { host, view, asked, src: source.createSource(view, "acme"), done: () => { host.close(); view.close(); } };
}

test("the view subscribes on its port and hears its stream by id, with the end's why", async () => {
  const { host, asked, src, done } = wire();
  try {
    const events = [];
    const ends = [];
    src.subscribe("live", (e) => events.push(e), (why) => ends.push(why));
    await until(() => asked.length === 1);
    const id = asked[0].id;
    assert.deepEqual(asked[0], { type: "subscribe", v: 1, id, path: "f/acme/live" });
    assert.match(id, /^[A-Za-z0-9_-]{1,32}$/);
    host.postMessage({ type: "event", v: 1, id: "other", name: "hello", data: "{}" });
    host.postMessage({ type: "event", v: 1, id, name: "hello", data: '{"kind":"hello"}', extra: true });
    host.postMessage({ type: "end", v: 1, id, why: "refused" });
    host.postMessage({ type: "event", v: 1, id, name: "late", data: "{}" });
    await until(() => ends.length === 1);
    await new Promise((r) => setTimeout(r, 20));
    assert.deepEqual(events, [{ name: "hello", data: '{"kind":"hello"}' }], "its own events, none after the end");
    assert.deepEqual(ends, ["refused"], "the end's why reaches the caller");
  } finally {
    done();
  }
});

test("an unsubscribed stream is heard no more, and a word a release adds is still an end", async () => {
  const { host, asked, src, done } = wire();
  try {
    const a = [];
    const b = [];
    const stop = src.subscribe("live", (e) => a.push(e), (why) => a.push(why));
    src.subscribe("live", (e) => b.push(e.name), (why) => b.push("end:" + why));
    await until(() => asked.length === 2);
    assert.notEqual(asked[0].id, asked[1].id, "each stream its own id");
    stop();
    for (const m of asked) host.postMessage({ type: "event", v: 1, id: m.id, name: "hello", data: "{}" });
    host.postMessage({ type: "end", v: 1, id: asked[1].id, why: "moved-on" });
    await until(() => b.length === 2);
    assert.deepEqual(a, []);
    assert.deepEqual(b, ["hello", "end:moved-on"]);
  } finally {
    done();
  }
});

test("a host that will not relay ends a stream that heard nothing refused; a busy host, down", async () => {
  for (const [code, why] of [["unknown", "refused"], ["too-many", "down"]]) {
    const { host, asked, src, done } = wire();
    try {
      const ends = [];
      src.subscribe("live", () => {}, (w) => ends.push(w));
      await until(() => asked.length === 1);
      host.postMessage({ type: "error", v: 1, code, text: "no" });
      assert.ok(await until(() => ends.length === 1), code);
      assert.deepEqual(ends, [why], code);
    } finally {
      done();
    }
  }
});

test("an error code this release does not know ends the subscribe it answers as a refusal", async () => {
  const { host, asked, src, done } = wire();
  try {
    const ends = [];
    src.subscribe("live", () => {}, (w) => ends.push(w));
    await until(() => asked.length === 1);
    host.postMessage({ type: "error", v: 1, code: "brand-new", text: "no" });
    assert.ok(await until(() => ends.length === 1));
    assert.deepEqual(ends, ["refused"], "the vendored error schema: a code not known is read as a refusal");
  } finally {
    done();
  }
});

test("an error that may answer another message ends no stream, and the stream goes on", async () => {
  const { host, asked, src, done } = wire();
  try {
    const events = [];
    const ends = [];
    const asking = src.get("/state");
    src.subscribe("live", (e) => events.push(e.name), (w) => ends.push(w));
    await until(() => asked.length === 2);
    // The ask may be the one refused (busy, too many): the stream is kept.
    host.postMessage({ type: "error", v: 1, code: "too-many", text: "no" });
    assert.equal((await asking).status, 0, "the asks waiting are lost, as before");
    host.postMessage({ type: "event", v: 1, id: asked[1].id, name: "hello", data: "{}" });
    assert.ok(await until(() => events.length === 1));
    await new Promise((r) => setTimeout(r, 20));
    assert.deepEqual(events, ["hello"], "its later events still come");
    assert.deepEqual(ends, [], "an error that names no stream ends none");
  } finally {
    done();
  }
});

test("a stream open before an ask is not ended by the ask's error", async () => {
  const { host, asked, src, done } = wire();
  try {
    const ends = [];
    const events = [];
    src.subscribe("live", (e) => events.push(e.name), (w) => ends.push(w));
    await until(() => asked.length === 1);
    void src.get("/state");
    await until(() => asked.length === 2);
    host.postMessage({ type: "error", v: 1, code: "unknown", text: "no" });
    host.postMessage({ type: "event", v: 1, id: asked[0].id, name: "hello", data: "{}" });
    assert.ok(await until(() => events.length === 1));
    await new Promise((r) => setTimeout(r, 20));
    assert.deepEqual(ends, []);
  } finally {
    done();
  }
});

test("an error is the subscribe's once every other message it could answer was taken", async () => {
  const { host, asked, src, done } = wire();
  try {
    const ends = [];
    void src.get("/state");
    src.subscribe("live", () => {}, (w) => ends.push(w));
    await until(() => asked.length === 2);
    host.postMessage({ type: "error", v: 1, code: "unknown", text: "no" });
    await new Promise((r) => setTimeout(r, 30));
    assert.deepEqual(ends, [], "the ask was still unanswered: the error may be its");
    host.postMessage({ type: "response", v: 1, id: asked[0].id, status: 200, body: {} });
    assert.ok(await until(() => ends.length === 1), "the ask's reply shows the host took it");
    assert.deepEqual(ends, ["refused"]);
  } finally {
    done();
  }
});

test("a host that relays nothing refuses each message in turn, and the stream ends refused", async () => {
  const { host, asked, src, done } = wire();
  try {
    const ends = [];
    void src.get("/state");
    void src.get("/tickets");
    src.subscribe("live", () => {}, (w) => ends.push(w));
    await until(() => asked.length === 3);
    for (let i = 0; i < 3; i++) host.postMessage({ type: "error", v: 1, code: "unknown", text: "no" });
    assert.ok(await until(() => ends.length === 1));
    assert.deepEqual(ends, ["refused"]);
  } finally {
    done();
  }
});

test("a subscribe sent before other messages ends refused when later errors rule the others out", async () => {
  // The host refuses each message in the order the view sent it; the
  // subscribe is not the last, so its doubt is settled by the errors that
  // follow, not by a reply.
  const orders = [
    ["subscribe", "get"],
    ["get", "subscribe", "get"],
    ["subscribe", "get", "get"],
  ];
  for (const order of orders) {
    const { host, asked, src, done } = wire();
    try {
      const ends = [];
      for (const kind of order) {
        if (kind === "get") void src.get("/state");
        else src.subscribe("live", () => {}, (w) => ends.push(w));
      }
      await until(() => asked.length === order.length);
      for (let i = 0; i < order.length; i++) host.postMessage({ type: "error", v: 1, code: "unknown", text: "no" });
      assert.ok(await until(() => ends.length === 1, 500), order.join(",") + ": the stream ends");
      assert.deepEqual(ends, ["refused"], order.join(","));
    } finally {
      done();
    }
  }
});

test("two subscribes each refused in turn both end", async () => {
  const { host, asked, src, done } = wire();
  try {
    const a = [];
    const b = [];
    src.subscribe("live", () => {}, (w) => a.push(w));
    src.subscribe("live", () => {}, (w) => b.push(w));
    await until(() => asked.length === 2);
    host.postMessage({ type: "error", v: 1, code: "unknown", text: "no" });
    host.postMessage({ type: "error", v: 1, code: "busy", text: "no" });
    assert.ok(await until(() => a.length === 1 && b.length === 1, 500));
    assert.deepEqual([a, b], [["refused"], ["down"]], "each ends with the code of the error that was its own");
  } finally {
    done();
  }
});

test("a path that could leave the factory scope is never sent, and its stream ends refused", async () => {
  const { asked, src, done } = wire();
  try {
    const bad = ["", "/live", "../live", "live/../../x", "./live", "live/./x", "http://elsewhere/live", "//elsewhere/live", "live\\..\\x", "live#x", "li ve", "live\nx", "%2e%2e/x", "live/%2E%2e/x", "live//x", "live/%2e%2ex", "live/x%2E", "live%2f..%2fx", "li%5c..%5cx", "live%2Fx"];
    const ends = [];
    for (const path of bad) src.subscribe(path, () => {}, (w) => ends.push(path + "=" + w));
    assert.ok(await until(() => ends.length === bad.length, 500), "each ends");
    assert.deepEqual(ends, bad.map((p) => p + "=refused"));
    src.subscribe("live", () => {});
    assert.ok(await until(() => asked.length === 1));
    await new Promise((r) => setTimeout(r, 20));
    assert.deepEqual(asked.map((m) => m.path), ["f/acme/live"], "only the path inside the scope reached the host, under it");
  } finally {
    done();
  }
});

test("the stream's news is read as the annex wrote it, and what follows an end is told", () => {
  assert.deepEqual(live.readNews({ name: "needs", data: '{"kind":"needs","needs":[]}' }), { kind: "needs", needs: [] });
  assert.deepEqual(live.readNews({ name: "board.updated", data: '{"event":"board.updated"}' }), { kind: "board.updated", data: { event: "board.updated" } });
  assert.deepEqual(live.readNews({ name: "x", data: "plain" }), { kind: "x", data: "plain" });
  assert.deepEqual(live.afterEnd("refused", true, 1000), { again: false, wait: 1000, note: live.LIVE_REFUSED });
  assert.deepEqual(live.afterEnd("down", false, 4000), { again: true, wait: 4000, note: live.ROOM_DOWN });
  assert.deepEqual(live.afterEnd("lost", true, 4000), { again: true, wait: live.RETRY.soon, note: null });
  assert.deepEqual(live.afterEnd("lost", true, 4000, 2), { again: true, wait: live.RETRY.soon * 4, note: null }, "lost ends in a row double");
  assert.equal(live.afterEnd("lost", true, 4000, 20).wait, live.RETRY.most);
  assert.deepEqual(live.afterEnd("lost", false, 4000), { again: true, wait: 4000, note: null });
  assert.deepEqual(live.afterEnd("closed", true, 1000), { again: false, wait: 1000, note: null });
  assert.deepEqual(live.afterEnd("unheard-of", true, 1000), { again: false, wait: 1000, note: live.LIVE_REFUSED }, "a word this release does not know is a refusal");
});

/** A room of the test's own around mountLive: a source it plays, a toast it records, a clock of its own. */
function room() {
  const subs = [];
  const notes = [];
  const patched = [];
  const timers = [];
  const window = {
    setTimeout: (fn, ms) => { timers.push({ fn, ms }); return timers.length; },
    clearTimeout: () => {},
  };
  const ctx = {
    document: { defaultView: window },
    store: { state: {}, actions: { patch: (p) => patched.push(p) } },
    source: {
      subscribe: (path, onEvent, onEnd) => {
        subs.push({ path, onEvent, onEnd });
        return () => {};
      },
    },
    toast: (text, action) => notes.push([text, action]),
    confirm: async () => false,
  };
  return { ctx, subs, notes, patched, timers };
}

test("the room says it is out of reach while its annex is down, asks again with a doubling wait, and clears once back", () => {
  const r = room();
  live.mountLive(r.ctx);
  assert.equal(r.subs.length, 1);
  assert.equal(r.subs[0].path, "live", "the stream's path is relative to the factory scope");
  r.subs[0].onEnd("down");
  assert.deepEqual(r.notes, [[live.ROOM_DOWN, null]], "a standing note");
  assert.deepEqual(r.timers.map((t) => t.ms), [live.RETRY.first], "asked again after the first wait");
  r.timers[0].fn();
  r.subs[1].onEnd("down");
  r.timers[1].fn();
  r.subs[2].onEnd("down");
  assert.deepEqual(r.timers.map((t) => t.ms), [1000, 2000, 4000], "each failure doubles the wait");
  assert.equal(r.notes.length, 1, "the note is said once");
  r.timers[2].fn();
  r.subs[3].onEvent({ name: "hello", data: '{"kind":"hello","at":1}' });
  assert.deepEqual(r.notes.at(-1), ["", null], "the stream back clears it");
  r.subs[3].onEnd("lost");
  assert.equal(r.timers.at(-1).ms, live.RETRY.soon, "a stream that spoke and was closed is asked for again soon");
  r.timers.at(-1).fn();
  r.subs[4].onEnd("down");
  assert.equal(r.timers.at(-1).ms, 1000, "the wait starts over once it was back");
});

test("a stream that speaks and is lost at once is asked for again damped, well under the host's 20 messages a second", async () => {
  let subs = 0;
  const ctx = {
    document: { defaultView: globalThis },
    store: { state: {}, actions: { patch: () => {} } },
    source: {
      subscribe: (path, onEvent, onEnd) => {
        subs += 1;
        let live = true;
        setTimeout(() => {
          if (!live) return;
          onEvent({ name: "hello", data: '{"kind":"hello"}' });
          onEnd("lost");
        }, 0);
        return () => {
          live = false;
        };
      },
    },
    toast: () => {},
    confirm: async () => false,
  };
  const stop = live.mountLive(ctx);
  try {
    await new Promise((r) => setTimeout(r, 1000));
  } finally {
    stop();
  }
  assert.ok(subs >= 2, "a lost stream is asked for again: " + subs);
  assert.ok(subs <= 5, "subscribes in a second: " + subs);
});

test("a refused read ends the room's stream for good and the page says so", () => {
  const r = room();
  live.mountLive(r.ctx);
  r.subs[0].onEvent({ name: "hello", data: '{"kind":"hello"}' });
  r.subs[0].onEnd("refused");
  assert.deepEqual(r.notes, [[live.LIVE_REFUSED, null]]);
  assert.equal(r.timers.length, 0, "nothing is asked again");
  assert.equal(r.subs.length, 1);
});

test("an end with a word this release does not know is a refusal, and the page says it is not live", () => {
  const r = room();
  live.mountLive(r.ctx);
  r.subs[0].onEvent({ name: "hello", data: '{"kind":"hello"}' });
  r.subs[0].onEnd("unheard-of");
  assert.deepEqual(r.notes, [[live.LIVE_REFUSED, null]]);
  assert.equal(r.timers.length, 0, "nothing is asked again");
});

test("the stream's reach is the standing note, its needs go to the store, and the chat hears its own kinds", () => {
  const r = room();
  const chat = [];
  const stop = live.onChatEvent((e) => chat.push([e.kind, e.cid]));
  const tickets = [];
  const stopTickets = live.onLive("tickets", (e) => tickets.push(e.tickets.length));
  try {
    live.mountLive(r.ctx);
    const say = (kind, o = {}) => r.subs[0].onEvent({ name: kind, data: JSON.stringify({ kind, ...o }) });
    say("hello", { at: 1 });
    say("reach", { error: "Live updates cannot be reached; trying again." });
    say("reach", { error: "" });
    say("needs", { needs: [{ kind: "left", text: "x" }] });
    say("line", { cid: "c1", line: {} });
    say("chat", { chat: { cid: "c2" } });
    say("done", { cid: "c1", decision: false });
    say("gone", { cid: "c3" });
    say("tickets", { tickets: [{ n: 1 }] });
    stop();
    say("line", { cid: "c9" });
  } finally {
    stop();
    stopTickets();
  }
  assert.deepEqual(r.notes, [["Live updates cannot be reached; trying again.", null], ["", null]]);
  assert.deepEqual(r.patched, [{ needs: [{ kind: "left", text: "x" }] }]);
  assert.deepEqual(chat, [["line", "c1"], ["chat", "c2"], ["done", "c1"], ["gone", "c3"]]);
  assert.deepEqual(tickets, [1]);
});
