// Fake F2 FakeRelayHost, the oracle's built target (the oracle's
// prototype/oracle/built/page.mjs), plays the host element around the
// built view: on the load it hands the view one port in a
// `{type: "port", v: 1}` message, keeps what the view answers on it, and
// refuses what the view must not send yet by name. It answers each ready
// with its context, then its output, as the host element does. The
// relayed `request` is answered through the shared relay module
// (built/relay.mjs) on the fetch the driver hands the fake, paired by
// `id`, with a `response`, or an `end` when there is none to give; the
// host's answer to a press is P4, so it still fails the run by name, and a
// `subscribe` is
// relayed through the same module (P6; tests/live.test.mjs holds the
// stream's own cases). The tests drive it on a window of
// their own, as the kit's built driver does in jsdom. The oracle's
// `npm run test:both` runs the same fake for every scenario run on the
// built view. No network, no clock: the fetch here is a stand-in.
import { MessageChannel } from "node:worker_threads";
import test from "node:test";
import assert from "node:assert/strict";

import { API_ROOT, relayCall, responseMessage } from "../prototype/oracle/built/relay.mjs";

const view = await import(new URL("../dist/view/view.js", import.meta.url).href);
const source = await import(new URL("../dist/view/source.js", import.meta.url).href);
const { Page } = await import(new URL("../prototype/oracle/built/page.mjs", import.meta.url).href);

// Node has no ErrorEvent: the errors the fake reports on the window carry
// their message this way, as jsdom's do.
class FakeErrorEvent extends Event {
  /** @param {string} type @param {{ message?: string }} [o] */
  constructor(type, o = {}) {
    super(type, o);
    this.message = o.message || "";
  }
}

// A window of the tests' own: it keeps the message events the fake
// dispatches, so the test can take the port the view was handed and speak
// from the view's side.
function fakeWindow() {
  const listeners = {};
  const dispatched = [];
  return {
    Event,
    ErrorEvent: FakeErrorEvent,
    parent: {},
    dispatched,
    addEventListener(type, listener) {
      (listeners[type] ||= []).push(listener);
    },
    dispatchEvent(e) {
      dispatched.push(e);
      for (const listener of listeners[e.type] || []) listener(e);
    },
  };
}

/** Waits until `cond` holds, once per port turn, to the patience limit. */
async function until(cond, ms = 2000) {
  const end = Date.now() + ms;
  while (!cond() && Date.now() < end) await new Promise((r) => setTimeout(r, 10));
  return cond();
}

/** A fetch that records its calls and answers what the test hands it. */
function recorder(answer = { status: 200, text: "{}" }) {
  const calls = [];
  const fetchHere = async (url, init = {}) => {
    calls.push({ url: String(url), init });
    return { status: answer.status, text: async () => answer.text };
  };
  return { calls, fetchHere };
}

// One load of the built view under the fake: the view answers the port
// with ready, and the fake keeps it.
async function load(fetchHere = async () => ({ status: 500, text: async () => "" })) {
  const window = fakeWindow();
  view.listen(window);
  const page = Page.start({ window, fetch: fetchHere });
  // A port left open keeps Node's event loop up: a load that fails must
  // close the pair before it throws.
  if (!(await until(() => page.said.ready))) {
    page.stop();
    assert.fail("the view did not answer the port the fake hands it");
  }
  assert.deepEqual(page.said.ready, { type: "ready", v: 1 });
  return { page, viewPort: window.dispatched[0].ports[0] };
}

test("fake F2 FakeRelayHost hands the view one port and keeps its ready", async () => {
  const { page } = await load();
  assert.deepEqual(page.said.other, [], "the view answers the port with ready and nothing else");
  page.stop();
});

test("fake F2 FakeRelayHost refuses a press before its hook is built", async () => {
  const { page, viewPort } = await load();
  try {
    // The view has no press yet: one that arrives anyway fails the
    // run by name, naming the pull request that builds the host's answer.
    viewPort.postMessage({ type: "press", v: 1, action: "go", nonce: "n1" });
    assert.ok(await until(() => page.said.other.length), "the press is refused by name");
  } finally {
    page.stop();
  }
  assert.equal(page.said.other.length, 1);
  assert.match(page.said.other[0], /press/);
  assert.match(page.said.other[0], /P4/);
});

test("fake F2 FakeRelayHost relays a subscribe by id, and closes what is open when the load stops", async () => {
  // The relay's second half (P6): the stream rides the same relay module,
  // and the fake closes what is still open when the load goes (its end,
  // "closed", goes to a port that is closing with it).
  const calls = [];
  const fetchHere = async (url, init = {}) => {
    calls.push({ url: String(url), signal: init.signal });
    const body = new ReadableStream({
      start(c) {
        c.enqueue(new TextEncoder().encode('event: hello\ndata: {"kind":"hello","at":1}\n\n'));
        init.signal?.addEventListener("abort", () => c.error(new Error("aborted")));
      },
    });
    return new Response(body, { status: 200, headers: { "content-type": "text/event-stream" } });
  };
  const { page, viewPort } = await load(fetchHere);
  const heard = [];
  viewPort.onmessage = (event) => heard.push(event.data);
  viewPort.postMessage({ type: "subscribe", v: 1, id: "s9", path: "f/acme-web/live" });
  assert.ok(await until(() => heard.some((m) => m.type === "event")), "the stream's first event came");
  page.stop();
  viewPort.onmessage = null;
  assert.deepEqual(page.said.other, [], "a subscribe is no longer refused by name");
  assert.deepEqual(heard.filter((m) => m.type === "event" || m.type === "end"), [{ type: "event", v: 1, id: "s9", name: "hello", data: '{"kind":"hello","at":1}' }]);
  assert.deepEqual(calls.map((c) => c.url), ["/api/f/acme-web/live"], "the stream's path is read under the annex's API root");
  assert.equal(calls[0].signal.aborted, true, "the load's stop closed the stream");
});

test("fake F2 FakeRelayHost refuses a fifth open stream and a subscribe that reuses an open id, and makes neither", async () => {
  // The relay contract (tehas-app/tehas-factory#4517): a load holds at
  // most 4 open streams; an id names one stream while it is open. The
  // contract names no error code for the cap, so a fifth stream ends
  // refused by its own id (a busy code would be read as out of reach and
  // asked again for good). A reused id is refused by the host's error,
  // which names no stream, so the open one that shares the id is not
  // ended by it.
  const calls = [];
  const fetchHere = async (url, init = {}) => {
    calls.push(String(url));
    const body = new ReadableStream({
      start(c) {
        c.enqueue(new TextEncoder().encode('event: hello\ndata: {}\n\n'));
        init.signal?.addEventListener("abort", () => c.error(new Error("aborted")));
      },
    });
    return new Response(body, { status: 200, headers: { "content-type": "text/event-stream" } });
  };
  const { page, viewPort } = await load(fetchHere);
  const heard = [];
  viewPort.onmessage = (event) => heard.push(event.data);
  try {
    for (const id of ["s1", "s2", "s3", "s4"]) viewPort.postMessage({ type: "subscribe", v: 1, id, path: "f/acme-web/live" });
    assert.ok(await until(() => heard.filter((m) => m.type === "event").length === 4), "four streams open");
    viewPort.postMessage({ type: "subscribe", v: 1, id: "s5", path: "f/acme-web/live" });
    assert.ok(await until(() => heard.some((m) => m.type === "end")), "the fifth is refused");
    assert.deepEqual(heard.filter((m) => m.type === "end"), [{ type: "end", v: 1, id: "s5", why: "refused" }], "it ends by its own id, refused");
    assert.equal(calls.length, 4, "the fifth stream is never opened");
    viewPort.postMessage({ type: "subscribe", v: 1, id: "s2", path: "f/acme-web/live" });
    assert.ok(await until(() => heard.some((m) => m.type === "error")), "an open id reused is refused");
    const reused = heard.find((m) => m.type === "error");
    assert.equal(reused.code, "malformed");
    assert.equal(typeof reused.text, "string");
    assert.equal(reused.id, undefined, "a host error names no stream");
    assert.equal(calls.length, 4, "a reused id opens nothing");
    assert.deepEqual(heard.filter((m) => m.type === "end").map((m) => m.id), ["s5"], "no open stream was ended");
    assert.deepEqual(page.said.other, []);
  } finally {
    page.stop();
    viewPort.onmessage = null;
  }
});

test("fake F2 FakeRelayHost answers each ready with its context, then its output", async () => {
  const { page, viewPort } = await load();
  const heard = [];
  viewPort.onmessage = (event) => heard.push(event.data);
  try {
    assert.ok(await until(() => heard.length >= 2), "the host answered the ready");
    assert.deepEqual(heard[0], { type: "context", v: 1, part: "acme-web", view: "room", theme: "light", locale: "en-GB", protocol: 1, framed: null });
    assert.equal(heard[1].type, "output");
  } finally {
    viewPort.onmessage = null;
    page.stop();
  }
});

test("fake F2 FakeRelayHost answers the view's request through the relay, paired by id", async () => {
  const { calls, fetchHere } = recorder({ status: 200, text: '{"login":"alice"}' });
  const { page, viewPort } = await load(fetchHere);
  try {
    const heard = new Promise((done, fail) => {
      viewPort.onmessage = (event) => event.data.type === "response" && done(event.data);
      setTimeout(() => fail(new Error("the host never answered the ask")), 2000);
    });
    viewPort.postMessage({ type: "request", v: 1, id: "r9", method: "GET", path: "f/acme-web/state" });
    assert.deepEqual(await heard, { type: "response", v: 1, id: "r9", status: 200, body: { login: "alice" } });
    assert.equal(calls.length, 1);
    assert.equal(calls[0].url, "/api/f/acme-web/state", "the call goes under the annex's API root");
  } finally {
    viewPort.onmessage = null;
    page.stop();
  }
});

test("fake F2 FakeRelayHost skewed ends each call and each open stream reload, and makes no call", async () => {
  const calls = [];
  const fetchHere = async (url, init = {}) => {
    calls.push(String(url));
    const body = new ReadableStream({
      start(c) {
        c.enqueue(new TextEncoder().encode("event: hello\ndata: {}\n\n"));
        init.signal?.addEventListener("abort", () => c.error(new Error("aborted")));
      },
    });
    return new Response(body, { status: 200, headers: { "content-type": "text/event-stream" } });
  };
  const window = fakeWindow();
  view.listen(window);
  const page = Page.start({ window, fetch: fetchHere });
  const viewPort = window.dispatched[0].ports[0];
  const heard = [];
  viewPort.onmessage = (event) => heard.push(event.data);
  try {
    viewPort.postMessage({ type: "subscribe", v: 1, id: "s1", path: "f/acme-web/live" });
    assert.ok(await until(() => heard.some((m) => m.type === "event")), "the stream is open");
    window.obeyaHost.skew();
    viewPort.postMessage({ type: "request", v: 1, id: "c1", method: "GET", path: "f/acme-web/state" });
    viewPort.postMessage({ type: "subscribe", v: 1, id: "s2", path: "f/acme-web/live" });
    assert.ok(await until(() => heard.filter((m) => m.type === "end").length === 3));
    await new Promise((r) => setTimeout(r, 20));
    assert.deepEqual(heard.filter((m) => m.type === "end"), [
      { type: "end", v: 1, id: "s1", why: "reload" },
      { type: "end", v: 1, id: "c1", why: "reload" },
      { type: "end", v: 1, id: "s2", why: "reload" },
    ], "each ends reload, once, and the open stream says nothing else");
    assert.deepEqual(calls, ["/api/f/acme-web/live"], "nothing is asked of the annex once skewed");
    assert.ok(window.obeyaHost.said.some((m) => m.type === "request" && m.id === "c1"), "what the view said is kept");
  } finally {
    viewPort.onmessage = null;
    page.stop();
  }
});

test("the relay makes the call on the fetch it was given, and carries a body as JSON", async () => {
  const { calls, fetchHere } = recorder({ status: 201, text: '{"ok":true}' });
  const made = await relayCall(fetchHere, API_ROOT, { method: "post", path: "f/acme-web/t/3/view", body: { board: "build" } });
  assert.equal(calls[0].url, "/api/f/acme-web/t/3/view");
  assert.equal(calls[0].init.method, "POST");
  assert.equal(calls[0].init.body, '{"board":"build"}');
  assert.deepEqual(calls[0].init.headers, { "content-type": "application/json" });
  assert.deepEqual(made, { status: 201, body: { ok: true } });
  const text = recorder({ status: 502, text: "the program is out of reach" });
  assert.deepEqual(await relayCall(text.fetchHere, API_ROOT, { method: "GET", path: "f/acme-web/state" }), { status: 502, body: "the program is out of reach" }, "a body that is no JSON comes as its text");
});

test("a call the host could not make ends down, and a method off the list is refused and never made", async () => {
  const made = await relayCall(
    async () => {
      throw new Error("no route");
    },
    API_ROOT,
    { method: "GET", path: "f/acme-web/state" },
  );
  assert.deepEqual(made, { why: "down" });
  const quiet = recorder();
  const refused = await relayCall(quiet.fetchHere, API_ROOT, { method: "TRACE", path: "f/acme-web/state" });
  assert.equal(quiet.calls.length, 0, "a method off the list is never made");
  assert.deepEqual(refused, { why: "refused" });
});

test("the relay keeps the ask's query, so a search or a paging ask arrives whole", async () => {
  const { calls, fetchHere } = recorder({ status: 200, text: "[]" });
  await relayCall(fetchHere, API_ROOT, { method: "GET", path: "f/acme-web/search?q=track&in=chats" });
  assert.equal(calls[0].url, "/api/f/acme-web/search?q=track&in=chats", "the query rides along");
  await relayCall(fetchHere, API_ROOT, { method: "GET", path: "f/acme-web/tickets?offset=50" });
  assert.equal(calls[1].url, "/api/f/acme-web/tickets?offset=50");
});

test("the relay refuses a path that would leave the annex's API root", async () => {
  const quiet = recorder();
  const off = [
    "../fixture/reset", // dot segments: up and out of the root
    "f/acme-web/../../fixture/reset",
    "%2e%2e/x", // encoded dots
    ".%2E/x", // encoded the other way
    "/f/acme-web/state", // an address of its own, not a path under the root
    "//api.example/x", // protocol-relative
    "http://x/y", // an absolute URL
    "a//b", // a second slash
    "", // nothing
  ];
  for (const path of off) {
    const made = await relayCall(quiet.fetchHere, API_ROOT, { method: "POST", path });
    assert.deepEqual(made, { why: "refused" }, path + " is refused");
  }
  assert.equal(quiet.calls.length, 0, "a call that would leave the root is never made");
});

test("the relay refuses a path that leaves the root once its parser settles it", async () => {
  // The kit's built driver resolves every relayed address with the
  // WHATWG parser (new URL(url, SERVER), kit/driver-built.js), which
  // folds a backslash to a slash and drops tabs and newlines: a dot
  // segment can hide inside them, so these calls must be refused before
  // they are made, as their plain forms already are.
  const quiet = recorder();
  const off = [
    "f/.	./	./	./fixture/reset", // dots kept apart by tabs
    "f/.\n./\n./\n./fixture/reset", // and by newlines
    "f/.\r./\r./\r./fixture/reset", // and by carriage returns
    "f\\..\\..\\fixture/reset", // dot segments the backslash way
    "f/%2e%2e/fixture/reset", // encoded dots, plain and hidden
    "f/.	%2e/fixture/reset", // an encoded dot behind a tab
  ];
  for (const path of off) {
    const made = await relayCall(quiet.fetchHere, API_ROOT, { method: "POST", path });
    assert.deepEqual(made, { why: "refused" }, JSON.stringify(path) + " is refused");
  }
  assert.equal(quiet.calls.length, 0, "a call that would leave the root is never made");
  // A good call with a query still passes: the guard reads the path, not
  // the query, so what the query holds is the annex's own reading.
  const { calls, fetchHere } = recorder({ status: 200, text: "[]" });
  const made = await relayCall(fetchHere, API_ROOT, { method: "GET", path: "f/acme-web/search?q=a//b&offset=20" });
  assert.deepEqual(made, { status: 200, body: [] }, "a query with a double slash is the annex's to read");
  assert.equal(calls[0].url, "/api/f/acme-web/search?q=a//b&offset=20");
});

test("the host's refusal settles the waiting ask closed, status 0 with no body", async () => {
  // The host element answers a message it does not take with
  // {type: "error", v: 1, code, text} (host/fun/kit/plugin-view.js). A
  // host that cannot relay must leave the view with a named outcome, not
  // a page that stays busy forever (hard rule 4).
  const { port1: hostSide, port2: viewSide } = new MessageChannel();
  const src = source.createSource(viewSide, "acme-web");
  hostSide.onmessage = (event) => {
    if (event.data && event.data.type === "request") hostSide.postMessage({ type: "error", v: 1, code: "unknown", text: "no relay here" });
  };
  const answer = await Promise.race([
    src.get("/state"),
    new Promise((done) => setTimeout(() => done(null), 2000)),
  ]);
  hostSide.close();
  viewSide.close();
  assert.deepEqual(answer, { ok: false, status: 0, body: null }, "the refusal fails the ask closed");
});

test("the response names the call it answers, and a call with none is ended, as the wire has it", () => {
  assert.deepEqual(responseMessage({ id: "r7" }, { status: 200, body: [] }), {
    type: "response", v: 1, id: "r7", status: 200, body: [],
  });
  assert.deepEqual(responseMessage({ id: "r8" }, { why: "down" }), { type: "end", v: 1, id: "r8", why: "down" });
});

test("the view's ask and the host's relay meet on a port: request, then response by id", async () => {
  // The view end is the built source on its port; the host end plays the
  // oracle's fake host: it hears the ask and answers through the relay.
  const { port1: hostSide, port2: viewSide } = new MessageChannel();
  const src = source.createSource(viewSide, "acme-web");
  const { calls, fetchHere } = recorder({ status: 200, text: '{"factory":"acme-web"}' });
  const answered = new Promise((done) => {
    hostSide.onmessage = (event) => {
      const ask = event.data;
      void relayCall(fetchHere, API_ROOT, ask).then((made) => hostSide.postMessage(responseMessage(ask, made)));
      done(ask);
    };
  });
  const answer = src.get("/state");
  const ask = await answered;
  assert.deepEqual(ask, { type: "request", v: 1, id: ask.id, method: "GET", path: "f/acme-web/state" });
  assert.deepEqual(await answer, { ok: true, status: 200, body: { factory: "acme-web" } });
  assert.equal(calls[0].url, "/api/f/acme-web/state");
  hostSide.close();
  viewSide.close();
});
