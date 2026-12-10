// The room's scope and its calls on the host's port (tehas-app/tehas-annex-obeya#644):
// the host answers the room's ready with its context, and the room takes
// the factory it shows from that context alone, never from its own
// address. Every read and press then goes on the port as a `request`
// `{id, method, path, body?}` and the live news as a `subscribe`
// `{id, path}`, each path relative to the annex's API root under the
// factory's scope; the host answers with `response` `{id, status, body}`,
// `event` and `end` `{id, why}`. An end with why `reload` says the annex
// does not serve the version the room was loaded as. No network, no clock.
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

const CONTEXT = { type: "context", v: 1, part: "acme", view: "room", theme: "dark", locale: "fi-FI", protocol: 1, framed: "2.1.0" };

/** The view's end of a channel, the test playing the host on the other. */
function wire() {
  const { port1: host, port2: view } = new MessageChannel();
  const asked = [];
  host.onmessage = (e) => asked.push(e.data);
  return { host, view, asked, done: () => { host.close(); view.close(); } };
}

test("the room reads its scope from the host's context, whatever came before it", async () => {
  const { host, view, done } = wire();
  try {
    const told = source.readContext(view);
    host.postMessage({ type: "output", v: 1, run: null, files: [], next: "n1" });
    host.postMessage({ type: "context", v: 2, part: "other" });
    host.postMessage(CONTEXT);
    const c = await told;
    assert.deepEqual(c, { part: "acme", view: "room", theme: "dark", locale: "fi-FI", framed: "2.1.0" });
  } finally {
    done();
  }
});

test("a context outside its grammar names no factory", async () => {
  for (const part of [null, "", "Acme", "acme/../x", 7]) {
    const { host, view, done } = wire();
    try {
      const told = source.readContext(view);
      host.postMessage({ ...CONTEXT, part });
      assert.equal((await told).part, null, String(part));
    } finally {
      done();
    }
  }
});

test("a read goes on the port as a request under the factory's scope, paired by id", async () => {
  const { host, view, asked, done } = wire();
  try {
    const src = source.createSource(view, "acme");
    const read = src.get("/state");
    await until(() => asked.length === 1);
    const id = asked[0].id;
    assert.deepEqual(asked[0], { type: "request", v: 1, id, method: "GET", path: "f/acme/state" });
    assert.match(id, /^[A-Za-z0-9_-]{1,32}$/);
    host.postMessage({ type: "response", v: 1, id: "other", status: 500, body: null });
    host.postMessage({ type: "response", v: 1, id, status: 200, body: { login: "alice" } });
    assert.deepEqual(await read, { ok: true, status: 200, body: { login: "alice" } });
  } finally {
    done();
  }
});

test("a press carries its body as JSON, and a refusal's status and body come back as the annex said them", async () => {
  const { host, view, asked, done } = wire();
  try {
    const src = source.createSource(view, "acme");
    const press = src.request("PUT", "/anchors", JSON.stringify({ tasks: true }));
    const search = src.get("/search?q=" + encodeURIComponent("dark mode"));
    await until(() => asked.length === 2);
    assert.deepEqual(asked[0].body, { tasks: true });
    assert.equal(asked[0].method, "PUT");
    assert.equal(asked[0].path, "f/acme/anchors");
    assert.equal(asked[1].path, "f/acme/search?q=dark%20mode", "the query rides along");
    assert.notEqual(asked[0].id, asked[1].id, "each call its own id");
    host.postMessage({ type: "response", v: 1, id: asked[0].id, status: 409, body: { error: "Changed." } });
    assert.deepEqual(await press, { ok: false, status: 409, body: { error: "Changed." } });
    host.postMessage({ type: "response", v: 1, id: asked[1].id, status: 200, body: { hits: [] } });
    assert.deepEqual(await search, { ok: true, status: 200, body: { hits: [] } });
  } finally {
    done();
  }
});

test("the live news is a subscribe under the factory's scope", async () => {
  const { view, asked, done } = wire();
  try {
    const src = source.createSource(view, "acme");
    src.subscribe("live", () => {}, () => {});
    await until(() => asked.length === 1);
    assert.deepEqual(asked[0], { type: "subscribe", v: 1, id: asked[0].id, path: "f/acme/live" });
  } finally {
    done();
  }
});

test("a call that would leave the factory's scope is never sent, and settles closed", async () => {
  const { view, asked, done } = wire();
  try {
    const src = source.createSource(view, "acme");
    for (const path of ["/../other/state", "/%2e%2e/state", "//state", "/a/./b"]) {
      assert.deepEqual(await src.get(path), { ok: false, status: 0, body: null }, path);
    }
    await new Promise((r) => setTimeout(r, 20));
    assert.deepEqual(asked, []);
  } finally {
    done();
  }
});

test("a call ended reload settles closed and tells the room a newer version is ready, once per end", async () => {
  const { host, view, asked, done } = wire();
  try {
    const src = source.createSource(view, "acme");
    const told = [];
    src.onReload(() => told.push("reload"));
    const read = src.get("/state");
    const ends = [];
    src.subscribe("live", () => {}, (why) => ends.push(why));
    await until(() => asked.length === 2);
    host.postMessage({ type: "end", v: 1, id: asked[0].id, why: "reload" });
    assert.deepEqual(await read, { ok: false, status: 0, body: null });
    host.postMessage({ type: "end", v: 1, id: asked[1].id, why: "reload" });
    await until(() => ends.length === 1);
    assert.deepEqual(ends, ["reload"]);
    assert.deepEqual(told, ["reload", "reload"]);
  } finally {
    done();
  }
});

test("a call ended for any other why settles closed and says nothing of a newer version", async () => {
  const { host, view, asked, done } = wire();
  try {
    const src = source.createSource(view, "acme");
    const told = [];
    src.onReload(() => told.push("reload"));
    const reads = ["no-relay", "failed", "refused", "down", "later-word"].map(() => src.get("/state"));
    await until(() => asked.length === 5);
    ["no-relay", "failed", "refused", "down", "later-word"].forEach((why, i) => host.postMessage({ type: "end", v: 1, id: asked[i].id, why }));
    for (const r of reads) assert.deepEqual(await r, { ok: false, status: 0, body: null });
    assert.deepEqual(told, []);
  } finally {
    done();
  }
});

test("a stream ended reload is not asked again, and the page says nothing of being refused", () => {
  assert.deepEqual(live.afterEnd("reload", true, 1000), { again: false, wait: 1000, note: null });
  assert.deepEqual(live.afterEnd("reload", false, 1000), { again: false, wait: 1000, note: null });
});
