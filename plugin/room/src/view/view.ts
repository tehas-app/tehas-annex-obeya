// The room view's entry: the handshake and the mount. The channel is the
// host element's (the vendored vendor/tehas/host/fun/kit/plugin-view.js):
// each load is handed one MessageChannel port in a `{type: "port", v: 1}`
// message, and the view answers `{type: "ready", v: 1}` on that port
// (api/plugin-view-ready.schema.json). The port is taken from the parent
// window only, and once per load: a message from any other window is not
// the host speaking, and a second port would mount a second room fed by
// its sender. Once it has answered, it starts the room (app.ts) on that
// port: every ask of the annex rides it, and the frame's sandbox gives
// the view no other way out. The room is imported only then: what it
// draws with (Solid among them) must not sit on the path of a Node test
// that only reads the handshake.

import type { HostPort, MessageSource } from "./types.js";

// The channel's version, `v` of every message.
export const VERSION = 1;

// `ready` on the port the host handed us: the first message of each load.
export function answer(port: HostPort): void {
  port.postMessage({ type: "ready", v: VERSION });
}

// Listen for the one message the host sends on a load: the port, handed
// in the message's ports. Anything else is not the handshake, so the view
// lets it pass without a word. The host is the parent window: a message
// from a sibling frame or an opener is refused, unheard. After `ready`
// the room starts, once: outside a frame (a Node test of the handshake
// alone) there is no document to draw in, and the view stays a skeleton.
export function listen(target: MessageSource): void {
  let taken = false;
  target.addEventListener("message", (event) => {
    if (taken || event.source !== target.parent) return;
    const data = event.data as { type?: unknown; v?: unknown } | null;
    if (data === null || typeof data !== "object" || data.type !== "port" || data.v !== VERSION) {
      return;
    }
    const port = event.ports?.[0];
    if (port === undefined) {
      return;
    }
    taken = true;
    answer(port);
    if (typeof window !== "undefined" && typeof document !== "undefined") {
      void import("./app.js")
        .then((app) => app.boot(window, document, port))
        .catch((e: unknown) => {
          // A room that would not even load is the window's own error.
          if (typeof window.ErrorEvent === "function") {
            window.dispatchEvent(new window.ErrorEvent("error", { message: "the room would not load: " + String(e) }));
          }
        });
    }
  });
}

// In the frame the host opens, the window is there and the module starts
// by itself. In Node the tests call listen with a window of their own.
if (typeof window !== "undefined") {
  listen(window);
}
