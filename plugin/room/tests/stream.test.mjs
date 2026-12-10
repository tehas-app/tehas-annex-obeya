// The relay's second half (prototype/oracle/built/relay.mjs, P6,
// tehas-app/tehas-factory#4517): a view's subscribe {id, path} opens the
// annex's stream under the annex's API root, each event comes back as event
// {id, name, data} and its close as one end {id, why}: a refused read ends
// with "refused", an annex out of reach with "down", a stream the annex
// closed with "lost", one the host closed with "closed". No network: the
// fetch here is a stand-in.
import test from "node:test";
import assert from "node:assert/strict";

import { API_ROOT, endOf, relaySubscribe, sseReader } from "../prototype/oracle/built/relay.mjs";

/** Waits until `cond` holds, once per turn, to the patience limit. */
async function until(cond, ms = 2000) {
  const end = Date.now() + ms;
  while (!cond() && Date.now() < end) await new Promise((r) => setTimeout(r, 10));
  return cond();
}

/** A fetch answering one stream of `chunks`, then its close; it records each call. */
function streamer(chunks, { status = 200, type = "text/event-stream", hold = false } = {}) {
  const calls = [];
  const fetchHere = async (url, init = {}) => {
    calls.push({ url: String(url), init });
    const body = new ReadableStream({
      start(c) {
        for (const x of chunks) c.enqueue(new TextEncoder().encode(x));
        if (!hold) c.close();
        init.signal?.addEventListener("abort", () => c.error(new Error("aborted")));
      },
    });
    return new Response(body, { status, headers: { "content-type": type } });
  };
  return { calls, fetchHere };
}

/** What a relayed subscribe sent the view, once it ended. */
async function relayed(fetchHere, ask) {
  const sent = [];
  const close = relaySubscribe(fetchHere, API_ROOT, ask, (m) => sent.push(m));
  await until(() => sent.some((m) => m.type === "end"));
  return { sent, close };
}

test("the relay turns the annex's events into event messages and its close into end lost", async () => {
  const { calls, fetchHere } = streamer([
    'event: hello\ndata: {"kind":"hello","at":5}\n\n: keep\n\nevent: rea',
    'ch\ndata: {"kind":"reach","error":""}\r\n\r\n',
  ]);
  const { sent } = await relayed(fetchHere, { type: "subscribe", v: 1, id: "s1", path: "f/acme-web/live" });
  assert.deepEqual(sent, [
    { type: "event", v: 1, id: "s1", name: "hello", data: '{"kind":"hello","at":5}' },
    { type: "event", v: 1, id: "s1", name: "reach", data: '{"kind":"reach","error":""}' },
    { type: "end", v: 1, id: "s1", why: "lost" },
  ]);
  assert.equal(calls.length, 1);
  assert.equal(calls[0].url, "/api/f/acme-web/live", "the path is read under the annex's API root");
  assert.equal(calls[0].init.headers.accept, "text/event-stream");
});

test("a bare CR ends a line as the kit reads it, and a CR at a chunk's end may be half of a CRLF", async () => {
  const { fetchHere } = streamer([
    'event: hello\rdata: {"kind":"hello"}\r\r',
    'event: a\r',
    '\ndata: 1\r',
    '\n\r',
    '\nevent: b\rdata: 2\r\r',
  ]);
  const { sent } = await relayed(fetchHere, { id: "s6", path: "f/acme-web/live" });
  assert.deepEqual(sent, [
    { type: "event", v: 1, id: "s6", name: "hello", data: '{"kind":"hello"}' },
    { type: "event", v: 1, id: "s6", name: "a", data: "1" },
    { type: "event", v: 1, id: "s6", name: "b", data: "2" },
    { type: "end", v: 1, id: "s6", why: "lost" },
  ]);
});

test("a refused read ends the stream refused; an annex out of reach ends it down", async () => {
  for (const [status, why] of [[401, "refused"], [403, "refused"], [404, "refused"], [502, "down"], [500, "down"]]) {
    const { fetchHere } = streamer(['{"error":"no"}'], { status, type: "application/json" });
    const { sent } = await relayed(fetchHere, { id: "s2", path: "f/acme-web/live" });
    assert.deepEqual(sent, [{ type: "end", v: 1, id: "s2", why }], String(status));
  }
  const { sent } = await relayed(async () => { throw new TypeError("fetch failed"); }, { id: "s3", path: "f/acme-web/live" });
  assert.deepEqual(sent, [{ type: "end", v: 1, id: "s3", why: "down" }], "no answer at all is an annex out of reach");
  const { sent: plain } = await relayed(streamer(["{}"], { type: "application/json" }).fetchHere, { id: "s4", path: "f/acme-web/live" });
  assert.deepEqual(plain, [{ type: "end", v: 1, id: "s4", why: "refused" }], "an answer that is not a stream is no stream");
  assert.equal(endOf(200), null);
});

test("a subscribe that would leave the factory scope, or names no fit id, is refused and never made", async () => {
  for (const ask of [
    { id: "s1", path: "/live" },
    { id: "s1", path: "../f/other/live" },
    { id: "s1", path: "a/../../x" },
    { id: "s1", path: "a/%2e%2e/x" },
    { id: "s1", path: "https://elsewhere/live" },
    { id: "s1", path: "live\n" },
    { id: "s1", path: "a\\..\\x" },
    { id: "s1", path: "" },
    { id: "a.b", path: "f/acme-web/live" },
    { id: "x".repeat(33), path: "f/acme-web/live" },
    { path: "f/acme-web/live" },
  ]) {
    const { calls, fetchHere } = streamer([]);
    const { sent } = await relayed(fetchHere, ask);
    assert.equal(calls.length, 0, JSON.stringify(ask));
    assert.equal(sent.length, 1);
    assert.equal(sent[0].type, "end");
    assert.equal(sent[0].why, "refused", JSON.stringify(ask));
  }
});

test("the host's close ends an open stream closed, once, and nothing follows it", async () => {
  const { fetchHere } = streamer(['event: hello\ndata: {"kind":"hello"}\n\n'], { hold: true });
  const sent = [];
  const close = relaySubscribe(fetchHere, API_ROOT, { id: "s5", path: "f/acme-web/live" }, (m) => sent.push(m));
  await until(() => sent.length === 1);
  close();
  close();
  await new Promise((r) => setTimeout(r, 30));
  assert.deepEqual(sent.map((m) => m.type + (m.why ? ":" + m.why : "")), ["event", "end:closed"]);
});

test("the server-sent events are read as the kit reads them", () => {
  const got = [];
  const line = sseReader((name, data) => got.push([name, data]));
  for (const l of ["data: a", "data: b", "", "event: x", "", ": comment", "event: y", "data", "", "data:c", ""]) line(l);
  assert.deepEqual(got, [["message", "a\nb"], ["y", ""], ["message", "c"]]);
});

