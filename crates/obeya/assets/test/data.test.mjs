// The page's sources on the tehas kit (obeya-data.render.js), against a
// stand-in fetch: what reaches the controller when /state answers, when a
// feed is asked again, a press and the live stream. The library reads the
// document when it loads, so a bare one stands in for it.
import { test, beforeEach } from "node:test";
import assert from "node:assert/strict";

globalThis.document = /** @type {any} */ ({ createTreeWalker: () => ({}), createElement: () => ({ content: { textContent: "" }, innerHTML: "" }) });

const { again, each, envelopes, live, person, tickets } = await import("../obeya-data.render.js");
const { events } = await import("../kit/events.js");
const { ask } = await import("../obeya-routes.js");
const { resetPage } = await import("../kit/state.js");
const { usePage } = await import("../obeya-page.state.js");
const { DOWN } = await import("../obeya-text.js");

/** @type {Record<string, (init: any) => Response | Promise<Response>>} */
let routes = {};
let asked = 0;
globalThis.fetch = /** @type {any} */ (async (/** @type {string} */ url, /** @type {any} */ init) => {
  asked++;
  await new Promise((r) => setTimeout(r, 2));
  const path = url.replace(/^\/api\/f\/[^/]*/, "");
  const fn = routes[path];
  if (!fn) throw new TypeError("no route " + path);
  return fn(init);
});
const json = (status, body) => () => new Response(JSON.stringify(body), { status });
const settle = (ms = 30) => new Promise((r) => setTimeout(r, ms));

beforeEach(() => { resetPage(); routes = {}; asked = 0; });

test("/state asked again is heard even when it answers the same (a sign-in partway through)", async () => {
  routes["/state"] = json(200, { login: "ada", chats: [] });
  /** @type {string[]} */
  const heard = [];
  const stop = each((b) => { heard.push("took " + b.login); }, (why) => { heard.push("failed " + why); });
  await settle();
  person().refresh();
  await settle();
  assert.deepEqual(heard, ["took ada", "took ada"]);
  stop();
});

test("/state that fails says why, and a 401 is left to the sign-in", async () => {
  routes["/state"] = json(401, { error: "Sign in." });
  /** @type {string[]} */
  const heard = [];
  const stop = each(() => { heard.push("took"); }, (why) => { heard.push(why); });
  await settle();
  assert.deepEqual(heard, []);
  routes["/state"] = json(500, { error: "The store could not be read." });
  person().refresh();
  await settle();
  routes["/state"] = () => { throw new TypeError("offline"); };
  person().refresh();
  await settle();
  assert.equal(heard[0], "The store could not be read.");
  assert.equal(heard[1], DOWN);
  stop();
});

test("a feed asked again resolves once that answer lands, failed or not", async () => {
  routes["/tickets"] = json(200, { tickets: [] });
  const stop = each(() => {}, () => {});
  tickets();
  await settle();
  routes["/tickets"] = () => { throw new TypeError("offline"); };
  let done = false;
  again(tickets()).then(() => { done = true; });
  await settle();
  assert.equal(done, true, "resolved after a network failure");
  // A poll already out: the answer asked for is the one after it.
  routes["/tickets"] = () => new Promise((r) => setTimeout(() => r(new Response(JSON.stringify({ tickets: [] }), { status: 200 })), 20));
  tickets().refresh();
  await settle(5);
  const n = asked;
  done = false;
  again(tickets()).then(() => { done = true; });
  await settle(35);
  assert.equal(done, false, "not on the older answer");
  await settle(40);
  assert.equal(done, true);
  assert.equal(asked, n + 1);
  stop();
});

test("a status that is not 2xx is shown in place for tickets, never thrown", async () => {
  routes["/tickets"] = json(403, { error: "Your account cannot read this factory's repository." });
  const t = tickets();
  await settle();
  assert.deepEqual(t.data(), { down: true, error: "Your account cannot read this factory's repository." });
});

test("a press fails when a 2xx body is not JSON, and is unanswered when it could not be made", async () => {
  routes["/toured"] = () => new Response("ok", { status: 200 });
  assert.deepEqual(await ask.toured(), { ok: false, why: "down", said: DOWN, body: {} });
  routes["/toured"] = () => { throw new TypeError("offline"); };
  assert.deepEqual(await ask.toured(), { ok: false, why: "unanswered", said: DOWN, body: { error: DOWN } });
});

test("the live stream stops on a 4xx and says why, where the kit would try again", async () => {
  routes["/live"] = json(403, { error: "Your account cannot read this factory's repository." });
  /** @type {any[]} */
  const out = [];
  live([() => {}], (why, text) => { out.push([why, text]); });
  await settle(100);
  assert.deepEqual(out, [["refused", "Your account cannot read this factory's repository."]]);
  const n = asked;
  await settle(1200);
  assert.equal(asked, n, "not tried again");
});

test("the factory's events on the live stream are raised through the kit, a refused one dropped quietly", async () => {
  // As industry's sample has them (events.envelopes.sse), passed on by Obeya's server.
  const started = { api: 1, source: "acme-web", event: "cycle.started", data: { cycle: "431-1", blueprint: 431, started: "2026-11-18T11:20:00Z", how: "approved" }, when: "after", key: "431-1", at: "2026-11-18T11:20:00Z" };
  // Refused by the kit: a field that is not an envelope's, a name not in
  // api/events.txt, and an SSE name other than its envelope's event.
  const extra = { ...started, cleared: true };
  const unknown = { ...started, event: "cycle.renamed" };
  const sse = [
    "event: hello\ndata: " + JSON.stringify({ kind: "hello", at: 1 }),
    "event: cycle.started\ndata: " + JSON.stringify(started),
    "event: cycle.started\ndata: " + JSON.stringify(extra),
    "event: cycle.renamed\ndata: " + JSON.stringify(unknown),
    "event: cycle.ended\ndata: " + JSON.stringify(started),
    "event: releases\ndata: " + JSON.stringify({ kind: "releases" }),
  ].join("\n\n") + "\n\n";
  let served = 0;
  routes["/live"] = () => served++ ? new Response(null, { status: 204 }) : new Response(sse, { status: 200, headers: { "content-type": "text/event-stream" } });
  /** @type {any[]} */
  const raised = [];
  const hear = (/** @type {Event} */ e) => { raised.push(/** @type {CustomEvent} */ (e).detail); };
  events.addEventListener("tehas:cycle.started", hear);
  events.addEventListener("tehas:cycle.ended", hear);
  /** @type {string[]} */
  const own = [];
  /** @type {any[]} */
  const out = [];
  const before = { ...envelopes };
  const stop = live([(e) => { if (e.data && e.data.kind) own.push(e.data.kind); }], (why, text) => { out.push([why, text]); });
  await settle(100);
  stop();
  events.removeEventListener("tehas:cycle.started", hear);
  events.removeEventListener("tehas:cycle.ended", hear);
  assert.deepEqual(raised, [started], "the accepted envelope, as it came");
  assert.equal(envelopes.raised - before.raised, 1);
  assert.equal(envelopes.refused - before.refused, 3);
  assert.deepEqual(own, ["hello", "releases"], "Obeya's own events reach the page as before");
  assert.deepEqual(out, [], "nothing is said");
});

test("the server's line of a send goes only into the chat it was sent in", async () => {
  const p = usePage();
  p.actions.cur({ cid: "b", lines: [] });
  await settle(1);
  p.actions.line("a", { seq: 3, at: 0, who: "person", text: "hi" });
  await settle(1);
  assert.deepEqual(p.state.cur.lines, []);
  p.actions.line("b", { seq: 3, at: 0, who: "person", text: "hi" });
  await settle(1);
  assert.equal(p.state.cur.lines.length, 1);
});
