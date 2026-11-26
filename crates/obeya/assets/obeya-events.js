// The page's own event names, in one place: the live stream's kinds as the
// server writes them (src/live.rs, News::name), the islands' events by the
// kit's form, and the channel between the person's own windows.

/** The live stream's kinds, by what each says. */
export const LIVE = Object.freeze({
  opened: "hello", chatChanged: "chat", lineAdded: "line", chatRemoved: "gone", needsChanged: "needs",
  turnEnded: "done", ticketsChanged: "tickets", releasesChanged: "releases", ticketChanged: "ticket", sessionEnded: "signed_out", reach: "reach",
});

/** What island `island` says with `verb`, as the kit names it (island.js, eventFor). @param {string} island @param {string} verb */
export const islandEvent = (island, verb) => "obeya-" + island + ":" + verb;

/**
 * The person's other windows on factory `f`: a press made in one is told
 * to the others, which hear its key. Null where the browser has no channel.
 * @param {{ BroadcastChannel?: typeof BroadcastChannel }} w @param {string} f @param {(key: string) => void} heard
 * @returns {{ tell: (key: string) => void, close: () => void } | null}
 */
export function windows(w, f, heard) {
  if (!w.BroadcastChannel) return null;
  const c = new w.BroadcastChannel("obeya-presses:" + f);
  c.onmessage = (/** @type {MessageEvent} */ e) => { if (typeof e.data === "string") heard(e.data); };
  return { tell: (key) => c.postMessage(key), close: () => c.close() };
}
