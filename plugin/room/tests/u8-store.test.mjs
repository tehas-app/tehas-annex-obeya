// The person's /state fields the page store carries for the parts that
// follow them: whether the debug output is on (experimental), whether the
// tour was offered (toured) and whether the person may file (canFile).
// Before /state is read each is unknown or off, never a guess; after it,
// each is what /state said, and a field /state left out stays off.
import test from "node:test";
import assert from "node:assert/strict";
import { openPage, windowOr } from "./u8-page.mjs";

const dist = (name) => import(new URL("../dist/view/" + name + ".js", import.meta.url).href);

test("before /state the store holds the debug setting off, the tour mark unknown and filing off", async (t) => {
  if (!windowOr(t)) return;
  await openPage({});
  const { blank } = await dist("store");
  const s = blank();
  assert.equal(s.experimental, false);
  assert.equal(s.toured, null);
  assert.equal(s.canFile, false);
});

/**
 * Starts the room on a fake host port that answers /state with `state`
 * and every other ask with nothing, and waits until the page is no
 * longer busy. Hands back the page store.
 */
async function booted(t, state) {
  const p = await openPage({});
  const w = p.w;
  // The host's wire: its context first, then each call answered by id,
  // the path under the factory's scope the context named.
  const port = {
    onmessage: null,
    postMessage(m) {
      const body = m.path === "f/acme-web/state" ? state : m.path === "f/acme-web/tickets" ? { tickets: [] } : null;
      const status = body === null ? 404 : 200;
      setTimeout(() => port.onmessage?.({ data: { type: "response", v: 1, id: m.id, status, body: body ?? { error: "This is not here." } } }), 1);
    },
  };
  setTimeout(() => port.onmessage?.({ data: { type: "context", v: 1, part: "acme-web", view: "room", theme: null, locale: null, protocol: 1, framed: null } }), 1);
  w.document.body.setAttribute("aria-busy", "true");
  const quiet = console.error;
  console.error = () => {};
  t.after(() => {
    console.error = quiet;
  });
  const { boot } = await dist("app");
  boot(w, w.document, port);
  for (let i = 0; i < 400 && w.document.body.hasAttribute("aria-busy"); i++) await p.settled(10);
  assert.ok(!w.document.body.hasAttribute("aria-busy"), "the room started");
  const { useRoom } = await dist("store");
  return useRoom();
}

test("after /state the store holds each field as /state said it", async (t) => {
  if (!windowOr(t)) return;
  const store = await booted(t, { login: "ana", factory: "acme-web", experimental: true, toured: true, canFile: true, needs: [] });
  assert.equal(store.state.experimental, true, "experimental");
  assert.equal(store.state.toured, true, "toured");
  assert.equal(store.state.canFile, true, "canFile");
});

test("a field /state leaves out stays off, and the tour mark unknown", async (t) => {
  if (!windowOr(t)) return;
  const store = await booted(t, { login: "ana", factory: "acme-web", experimental: "yes", needs: [] });
  assert.equal(store.state.experimental, false, "only true turns it on");
  assert.equal(store.state.toured, null, "a mark not given is unknown");
  assert.equal(store.state.canFile, false);
});
