// How long an ask waits for its host. The host's relay settles every call
// it takes, and its slowest link gives a call 35 seconds, so the room
// waits past that: a slow write that the relay still answers reaches the
// room as answered, never as failed while the host still counts it in
// flight. A host that never answers still leaves the ask settled closed.
import test, { mock } from "node:test";
import assert from "node:assert/strict";

const dist = (name) => import(new URL("../dist/view/" + name + ".js", import.meta.url).href);
const source = await dist("source");

/** The page relay's limit for one call, the longest of the relay's links. */
const RELAY_MS = 35000;

/** A host port that keeps what the view sends, and a way to answer it. */
function hostPort() {
  const sent = [];
  const port = { onmessage: null, postMessage: (m) => sent.push(m) };
  const say = (m) => port.onmessage?.({ data: { v: 1, ...m } });
  return { port, sent, say };
}

test("the asks wait longer than the relay gives any call", () => {
  assert.ok(source.ASK_MS > RELAY_MS, `${source.ASK_MS} ms is past ${RELAY_MS} ms`);
});

test("a write the relay answers after fifteen seconds and before its own limit reaches the room answered", async (t) => {
  mock.timers.enable({ apis: ["setTimeout"] });
  t.after(() => mock.timers.reset());
  const { port, sent, say } = hostPort();
  const src = source.createSource(port, "acme");
  let settled = null;
  const ask = src.request("POST", "/t/7/act", JSON.stringify({ kind: "go" })).then((a) => (settled = a));
  assert.equal(sent.length, 1, "the write was sent");
  mock.timers.tick(RELAY_MS - 1);
  await Promise.resolve();
  assert.equal(settled, null, "the room still waits while the relay may answer");
  say({ type: "response", id: sent[0].id, status: 200, body: { done: true } });
  await ask;
  assert.deepEqual(settled, { ok: true, status: 200, body: { done: true } });
});

test("an ask its host never answers is still settled closed at the room's own limit", async (t) => {
  mock.timers.enable({ apis: ["setTimeout"] });
  t.after(() => mock.timers.reset());
  const { port } = hostPort();
  const src = source.createSource(port, "acme");
  let settled = null;
  const ask = src.get("/state").then((a) => (settled = a));
  mock.timers.tick(source.ASK_MS - 1);
  await Promise.resolve();
  assert.equal(settled, null);
  mock.timers.tick(1);
  await ask;
  assert.deepEqual(settled, { ok: false, status: 0, body: null });
});
