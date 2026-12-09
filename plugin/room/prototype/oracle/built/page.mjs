// The built view as the oracle runs it, under fake F2 FakeRelayHost:
// dist/view/view.js, imported as served, in the page the fixture serves
// (dist/view/index.html). Page.start plays the host element around the
// view as the vendored host/fun/kit/plugin-view.js does in a frame: on
// the load it hands the view one port in a `{type: "port", v: 1}` message,
// and the view answers `ready` on that port. What the view says the fake
// keeps, so a scenario can ask what the view sent; the skeleton view sends
// `ready` and nothing else.
//
// The host side the view does not need yet stays a named hook: a message
// that arrives before its hook is built fails the run by name, so
// built-only behaviour cannot slip in without the oracle seeing it. The
// host's `output`, `answer` and `error` are P4 and P5. The relayed `request`
// is answered here through the shared relay module (built/relay.mjs), on
// the driver's `fetch`, so the kit's quiet waits count every relayed call;
// a `subscribe` opens the annex's stream through the same module (P6), its
// events come back as `event` and its close as one `end`, and the fake
// ends every stream still open as "closed" when the load stops.
// The plugin's own relay tests (tests/f2.test.mjs) ride the same relay
// module, so the oracle's fake host and those tests cannot diverge.

import { API_PREFIX, OPEN_STREAMS, relayCall, relaySubscribe, replyMessage } from "./relay.mjs";

// The view's entry listens on the window that is there while the oracle
// imports this module, before the next page sets its own globals.
await import("../../../dist/view/view.js");

/** The messages a view may send its host, each with its hook. */
const VIEW_MESSAGES = {
  press: "the room view asks for a press, and the host's answer is P4",
};

export const Page = {
  /** @param {{ window: any, document: any, fetch: typeof fetch }} o */
  start({ window, fetch }) {
    const { port1: host, port2: view } = new MessageChannel();
    /** What the view has said: the fake's record, kept per page. */
    const said = { ready: null, other: [] };
    /** The streams this load opened and has not seen end: their closes, by id. */
    const streams = new Map();
    /** The host's error, which names no message (api/plugin-view-error.schema.json). */
    const refuse = (code, text) => host.postMessage({ type: "error", v: 1, code, text });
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
      if (type === "request") {
        // The U1 half of the wire: the call goes out on the driver's
        // fetch, and the answer comes back as a `reply` paired by `at`.
        void relayCall(fetch, API_PREFIX, d || {}).then((made) => {
          host.postMessage(replyMessage(d, made));
        });
        return;
      }
      if (type === "subscribe") {
        // The P6 half: the annex's stream, under the same root, its
        // events and its one end paired with the view's id. An id names
        // one stream while it is open, and a load holds at most
        // OPEN_STREAMS of them (the relay contract). On an open id the
        // host refuses with its error, which names no stream, so the open
        // one is not ended. Past the cap the new stream ends refused by
        // its own id: the contract names no error code for the cap, and a
        // busy code would be read as out of reach and asked again for
        // good. Neither is opened.
        const ask = d || {};
        const id = typeof ask.id === "string" ? ask.id : "";
        if (id !== "" && streams.has(id)) {
          refuse("malformed", "A stream with this id is already open.");
          return;
        }
        if (streams.size >= OPEN_STREAMS) {
          host.postMessage({ type: "end", v: 1, id, why: "refused" });
          return;
        }
        let open = true;
        const close = relaySubscribe(fetch, API_PREFIX, ask, (m) => {
          if (m.type === "end") {
            open = false;
            streams.delete(id);
          }
          host.postMessage(m);
        });
        if (open) streams.set(id, close);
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
        for (const close of [...streams.values()]) close();
        streams.clear();
        host.close();
        view.close();
      },
    };
  },
};
