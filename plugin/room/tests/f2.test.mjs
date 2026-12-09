// Fake F2 FakeRelayHost, the oracle's built target (the oracle's
// prototype/oracle/built/page.mjs), plays the host element around the
// built view: on the load it hands the view one port in a
// `{type: "port", v: 1}` message, keeps what the view answers on it, and
// refuses what the skeleton must not send yet by name. The tests drive it
// on a window of their own, as the kit's built driver does in jsdom. The
// oracle's `npm run test:both` runs the same fake for every scenario run
// on the built view; while the skeleton draws nothing, every scenario is
// designed in the prototype only, so none runs there yet.
import test from "node:test";
import assert from "node:assert/strict";

const view = await import(new URL("../dist/view/view.js", import.meta.url).href);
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

// One load of the built view under the fake: the view answers the port
// with ready, and the fake keeps it.
async function load() {
  const window = fakeWindow();
  view.listen(window);
  const page = Page.start({ window });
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
  assert.deepEqual(page.said.other, [], "the skeleton answers the port with ready and nothing else");
  page.stop();
});

test("fake F2 FakeRelayHost refuses a press before its hook is built", async () => {
  const { page, viewPort } = await load();
  try {
    // The skeleton has no press yet: one that arrives anyway fails the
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
