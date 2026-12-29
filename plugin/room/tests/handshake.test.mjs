// The skeleton view answers the port handshake: the host hands each load
// one MessageChannel port in a `{type: "port", v: 1}` message, and the
// view answers `{type: "ready", v: 1}` on that port, and nothing else
// (the channel of the vendored host element, host/fun/kit/plugin-view.js,
// and api/plugin-view-ready.schema.json). The tests run the built view
// from dist/, as the host will read it, on a window of their own.
import { once } from "node:events";
import { MessageChannel } from "node:worker_threads";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";
import assert from "node:assert/strict";

const require = createRequire(import.meta.url);
const { Ajv2020 } = require("ajv/dist/2020.js");

const room = dirname(dirname(fileURLToPath(import.meta.url)));
const view = await import(new URL("../dist/view/view.js", import.meta.url).href);

const readySchema = JSON.parse(
  readFileSync(join(room, "vendor", "tehas", "api", "plugin-view-ready.schema.json"), "utf8"),
);
const ajv = new Ajv2020({ strict: false, allErrors: true });
const validateReady = ajv.compile(readySchema);

// A window of the tests' own: it keeps the message listeners the view
// adds and lets the test hand it a message of its own. `parent` stands
// for the host's window: the view takes the port only from it, as it does
// in the frame the host opens.
function fakeWindow() {
  const listeners = [];
  const parent = { name: "the host's window" };
  return {
    parent,
    addEventListener(type, listener) {
      if (type === "message") listeners.push(listener);
    },
    send(data, ports = [], source = parent) {
      for (const listener of listeners) listener({ data, ports, source });
    },
  };
}

// The next message on a port: one that has to come is waited for, however
// busy the machine is, and `within` says how long none is waited for.
// A Node MessagePort hands its listener the message itself, not an event
// around it.
async function nextMessage(port, within = 10_000) {
  let timer;
  const none = new Promise((resolve) => (timer = setTimeout(() => resolve(undefined), within)));
  const next = once(port, "message").then(([message]) => message);
  return Promise.race([next, none]).finally(() => clearTimeout(timer));
}

test("the skeleton answers the port with ready and nothing else", async () => {
  const { port1, port2 } = new MessageChannel();
  view.answer(port1);
  assert.deepEqual(await nextMessage(port2), { type: "ready", v: 1 });
  assert.equal(validateReady({ type: "ready", v: 1 }), true, ajv.errorsText(validateReady.errors));
  assert.equal(await nextMessage(port2, 50), undefined, "the skeleton sends nothing after ready");
  port1.close();
  port2.close();
});

test("the view answers the host's port message on the port it brings", async () => {
  const window = fakeWindow();
  view.listen(window);
  const { port1, port2 } = new MessageChannel();
  window.send({ type: "port", v: 1 }, [port1]);
  assert.deepEqual(await nextMessage(port2), { type: "ready", v: 1 });
  port1.close();
  port2.close();
});

test("the view takes the port from its parent window only", async () => {
  // A sibling plugin frame or an opener that holds a reference to this
  // frame must not be able to hand the view its own port and become the
  // host of the person's asks (source.ts: the view speaks only on the
  // port the host handed this load).
  const window = fakeWindow();
  view.listen(window);
  const { port1, port2 } = new MessageChannel();
  window.send({ type: "port", v: 1 }, [port1], { name: "a stranger's window" });
  assert.equal(await nextMessage(port2, 50), undefined, "a port from another window is refused");
  window.send({ type: "port", v: 1 }, [port1]);
  assert.deepEqual(await nextMessage(port2), { type: "ready", v: 1 }, "the host's own port is taken");
  port1.close();
  port2.close();
});

test("the view takes one port per load: a second port message is refused", async () => {
  // A second port would mount a second room fed by that sender: the load
  // has one host, and the handshake answers once.
  const window = fakeWindow();
  view.listen(window);
  const { port1, port2 } = new MessageChannel();
  window.send({ type: "port", v: 1 }, [port1]);
  assert.deepEqual(await nextMessage(port2), { type: "ready", v: 1 });
  const { port1: second1, port2: second2 } = new MessageChannel();
  window.send({ type: "port", v: 1 }, [second1]);
  assert.equal(await nextMessage(second2, 50), undefined, "the second port falls on deaf ears");
  port1.close();
  port2.close();
  second1.close();
  second2.close();
});

test("the view lets any other message pass without a word", async () => {
  const window = fakeWindow();
  view.listen(window);
  const pairs = [];
  for (const data of [
    { type: "port", v: 2 }, // another channel version is not the handshake
    { type: "ready", v: 1 }, // a view does not answer a view message
    { type: "port", v: 1 }, // the port itself is missing
    null, // no message at all
  ]) {
    const { port1, port2 } = new MessageChannel();
    pairs.push([port1, port2]);
    window.send(data, data?.type === "port" && data.v === 1 ? [] : [port1]);
  }
  for (const [port1, port2] of pairs) {
    assert.equal(await nextMessage(port2, 50), undefined);
    // A MessagePort is on the event loop until it is closed: the run
    // would wait on every port left open.
    port1.close();
    port2.close();
  }
});
