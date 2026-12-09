// The built view as the oracle runs it, under fake F2 FakeRelayHost:
// dist/view/view.js, imported as served, in the page the fixture serves
// (dist/view/index.html). Page.start plays the host element around the
// view as the vendored host/fun/kit/plugin-view.js does in a frame: on
// the load it hands the view one port in a `{type: "port", v: 1}` message,
// and the view answers `ready` on that port. What the view says the fake
// keeps, so a scenario can ask what the view sent; the skeleton view sends
// `ready` and nothing else.
//
// The host side the skeleton does not need yet stays a named hook: a
// message that arrives before its hook is built fails the run by name, so
// built-only behaviour cannot slip in without the oracle seeing it. The
// host's `output`, `answer` and `error` are P4 and P5; the relayed
// `request` and `subscribe` (the U1 gap) come with tehas-app/tehas-factory#4485
// and tehas-app/tehas-industry#2528, and ride the driver's `fetch` to the
// fixture, P6, so the kit's quiet waits count every relayed call. The same
// relay will serve the Chromium frame tests of plugin/tests (hoststats's
// pattern), so the oracle's fake host and the frame tests cannot diverge.

// The view's entry listens on the window that is there while the oracle
// imports this module, before the next page sets its own globals.
await import("../../../dist/view/view.js");

/** The messages a view may send its host, each with its hook. */
const VIEW_MESSAGES = {
  press: "the room view asks for a press, and the host's answer is P4",
  request: "the view calls its annex, and the relay waits for U1 (P6)",
  subscribe: "the view opens its stream, and the relay waits for U1 (P6)",
};

export const Page = {
  /** @param {{ window: any, document: any, fetch: typeof fetch }} o */
  start({ window }) {
    const { port1: host, port2: view } = new MessageChannel();
    /** What the view has said: the fake's record, kept per page. */
    const said = { ready: null, other: [] };
    /**
     * A message the skeleton must not send yet: say its name, and fail
     * the scenario that caused it. Under the kit's built driver the
     * window is jsdom's, and an error on it is that scenario's page
     * error; the fake host never ends the oracle on its own.
     * @param {string} message
     */
    const report = (message) => {
      said.other.push(message);
      if (typeof window.ErrorEvent === "function") {
        window.dispatchEvent(new window.ErrorEvent("error", { message }));
      }
    };
    host.onmessage = (m) => {
      const d = m.data;
      const type = d && typeof d === "object" ? String(d.type) : String(d);
      if (type === "ready") {
        said.ready = d;
        return;
      }
      report(type in VIEW_MESSAGES
        ? "fake F2 FakeRelayHost: " + VIEW_MESSAGES[type]
        : "fake F2 FakeRelayHost: the view sent " + JSON.stringify(type) + ", which is not a view message");
    };
    const e = new window.Event("message");
    Object.defineProperties(e, {
      data: { value: { type: "port", v: 1 } },
      source: { value: window.parent },
      ports: { value: [view] },
    });
    window.dispatchEvent(e);
    return {
      said,
      stop() {
        host.close();
        view.close();
      },
    };
  },
};
