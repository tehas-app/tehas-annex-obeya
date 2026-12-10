// What the room does when its host does not say where it shows, and what
// it sends and says at the edges of the host's wire
// (tehas-app/tehas-annex-obeya#644): the room never waits for a context
// for good, a host that will not relay leaves it failed closed with a
// plain note, a search's asterisk reaches the port encoded, and a call the
// annex refused for the version says nothing beyond the room's own note
// that a newer version is ready.
import { MessageChannel } from "node:worker_threads";
import test from "node:test";
import assert from "node:assert/strict";
import { openPage, windowOr } from "./u8-page.mjs";

const dist = (name) => import(new URL("../dist/view/" + name + ".js", import.meta.url).href);
const source = await dist("source");

/** Waits until `cond` holds, once per turn, to the patience limit. */
async function until(cond, ms = 2000) {
  const end = Date.now() + ms;
  while (!cond() && Date.now() < end) await new Promise((r) => setTimeout(r, 10));
  return cond();
}

const NONE = { part: null, view: null, theme: null, locale: null, framed: null };

test("a search for a*b reaches the port with its asterisk encoded, and is answered", async () => {
  const { port1: host, port2: view } = new MessageChannel();
  const asked = [];
  host.onmessage = (e) => asked.push(e.data);
  try {
    const src = source.createSource(view, "acme");
    const read = src.get("/search?q=" + encodeURIComponent("a*b"));
    assert.ok(await until(() => asked.length === 1), "the search was sent");
    assert.equal(asked[0].path, "f/acme/search?q=a%2Ab");
    host.postMessage({ type: "response", v: 1, id: asked[0].id, status: 200, body: { hits: [] } });
    assert.deepEqual(await read, { ok: true, status: 200, body: { hits: [] } });
  } finally {
    host.close();
    view.close();
  }
});

test("a host that says no context within the limit leaves the room with no factory", async () => {
  const { port1: host, port2: view } = new MessageChannel();
  try {
    host.postMessage({ type: "output", v: 1, run: null, files: [], next: "n1" });
    const started = Date.now();
    assert.deepEqual(await source.readContext(view, 60), NONE);
    assert.ok(Date.now() - started < 1000, "it gives up at its limit");
  } finally {
    host.close();
    view.close();
  }
});

test("a host's error before any context leaves the room with no factory at once", async () => {
  const { port1: host, port2: view } = new MessageChannel();
  try {
    host.postMessage({ type: "error", v: 1, code: "unknown", text: "no" });
    const started = Date.now();
    assert.deepEqual(await source.readContext(view, 5000), NONE);
    assert.ok(Date.now() - started < 1000, "without waiting out the limit");
  } finally {
    host.close();
    view.close();
  }
});

/** The room started on a fake host port that plays `say` on each message; the page. */
async function room(t, say) {
  const p = await openPage({});
  const w = p.w;
  w.document.body.insertAdjacentHTML("beforeend", '<div class="obeya-toast" id="obeya-toast" role="status" hidden></div><div class="obeya-reload" id="obeya-reload" role="status" hidden>A newer version is ready.</div>');
  const port = { onmessage: null, postMessage: (m) => setTimeout(() => say(m, (r) => port.onmessage?.({ data: { v: 1, ...r } })), 1) };
  w.document.body.setAttribute("aria-busy", "true");
  const quiet = console.error;
  console.error = () => {};
  t.after(() => {
    console.error = quiet;
  });
  const { boot } = await dist("app");
  boot(w, w.document, port);
  // The view says ready itself; here the test stands in for the host's first word.
  setTimeout(() => say({ type: "ready", v: 1 }, (r) => port.onmessage?.({ data: { v: 1, ...r } })), 1);
  for (let i = 0; i < 300 && w.document.body.hasAttribute("aria-busy"); i++) await p.settled(10);
  return p;
}

const CONTEXT = { type: "context", part: "acme-web", view: "room", theme: null, locale: null, protocol: 1, framed: null };
const failedClosed = async (p) => {
  const { useRoom } = await dist("store");
  const { NO_FACTORY } = await dist("app");
  assert.ok(!p.d.body.hasAttribute("aria-busy"), "the page is no longer busy");
  assert.equal(useRoom().state.phase, "failed");
  assert.equal(p.d.getElementById("obeya-toast").textContent, NO_FACTORY);
  assert.equal(p.d.getElementById("obeya-toast").hidden, false);
};

test("a host that answers ready with an error leaves the room failed closed, with its note", async (t) => {
  if (!windowOr(t)) return;
  const p = await room(t, (m, reply) => {
    if (m.type === "ready") reply({ type: "error", code: "unknown", text: "no" });
  });
  await failedClosed(p);
});

test("a context that names no factory leaves the room failed closed, with its note", async (t) => {
  if (!windowOr(t)) return;
  for (const part of [null, "Not A Factory"]) {
    const p = await room(t, (m, reply) => {
      if (m.type === "ready") reply({ ...CONTEXT, part });
    });
    await failedClosed(p);
  }
});

test("a read the annex refuses for the version shows the room's note and no other", async (t) => {
  if (!windowOr(t)) return;
  const p = await room(t, (m, reply) => {
    if (m.type === "ready") reply(CONTEXT);
    else if (m.type === "request") reply({ type: "end", id: m.id, why: "reload" });
  });
  assert.ok(await until(() => !p.d.body.hasAttribute("aria-busy")));
  await p.settled(50);
  assert.equal(p.d.getElementById("obeya-reload").hidden, false, "the room says a newer version is ready");
  const toast = p.d.getElementById("obeya-toast");
  assert.ok(toast.hidden && toast.textContent === "", "and nothing else: " + JSON.stringify(toast.textContent));
});
