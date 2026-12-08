// The room view's entry: the skeleton of Obeya's room. It answers the
// port handshake and sends `ready`, and nothing else yet: the room
// itself, its calls and its stream come in later pull requests of the
// plugin line. The channel is the host element's (the vendored
// vendor/tehas/host/fun/kit/plugin-view.js): each load is handed one
// MessageChannel port in a `{type: "port", v: 1}` message, and the view
// answers `{type: "ready", v: 1}` on that port (api/plugin-view-ready.schema.json).

// The channel's version, `v` of every message.
export const VERSION = 1;

// The port the host handed this load: the one thing the view answers on.
export interface HostPort {
  postMessage(message: unknown): void;
}

// The frame's listener source, kept structural so the tests can hand the
// view a window of their own.
export interface MessageSource {
  addEventListener(
    type: "message",
    listener: (event: { data: unknown; ports?: readonly HostPort[] }) => void,
  ): void;
}

// `ready` on the port the host handed us: the first message of each load,
// and the only one the skeleton sends.
export function answer(port: HostPort): void {
  port.postMessage({ type: "ready", v: VERSION });
}

// Listen for the one message the host sends on a load: the port, handed
// in the message's ports. Anything else is not the handshake, so the
// view lets it pass without a word: a view sends `ready` and `press`
// only, and this skeleton has no press yet.
export function listen(target: MessageSource): void {
  target.addEventListener("message", (event) => {
    const data = event.data as { type?: unknown; v?: unknown } | null;
    if (data === null || typeof data !== "object" || data.type !== "port" || data.v !== VERSION) {
      return;
    }
    const port = event.ports?.[0];
    if (port !== undefined) {
      answer(port);
    }
  });
}

// In the frame the host opens, the window is there and the module starts
// by itself. In Node the tests call listen with a window of their own.
if (typeof window !== "undefined") {
  listen(window);
}
