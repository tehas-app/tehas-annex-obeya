// The serving side of the live stream (built/serve.mjs, P6): the annex's
// event stream is passed on as it comes, never kept to its end, and a
// reset may ask the serving side to stand in for an annex out of reach or
// refusing its stream for a while (`{"annex": {"after", "for", "as"}}`),
// cutting what is open then. Against the stand-in program
// (tests/fixtures/sample-program.mjs), on a loopback port.
import { spawn } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";
import assert from "node:assert/strict";

const room = dirname(dirname(fileURLToPath(import.meta.url)));
const SERVE = join(room, "prototype", "oracle", "built", "serve.mjs");
const STUB = join(room, "tests", "fixtures", "sample-program.mjs");

const REFUSING = join(room, "tests", "fixtures", "refusing-reset-program.mjs");

/** Starts serve.mjs on a stand-in program; resolves with its base and the child. */
async function startServe(program = STUB) {
  const child = spawn(process.execPath, [SERVE], { env: { ...process.env, OBEYA_BIN: program }, stdio: ["ignore", "ignore", "pipe"] });
  child.stderr.setEncoding("utf8");
  let out = "";
  const base = await new Promise((done, fail) => {
    const t = setTimeout(() => fail(new Error("serve.mjs did not serve:\n" + out)), 15000);
    child.stderr.on("data", (s) => {
      out += s;
      const m = out.match(/the fixture serves (http:\/\/127\.0\.0\.1:[0-9]+)\/app\//);
      if (m) { clearTimeout(t); done(m[1]); }
    });
  });
  return { base, child };
}

/** The first chunk of a stream's body as text, within the patience limit. @param {Response} r */
async function firstChunk(r) {
  const reader = r.body.getReader();
  const got = await Promise.race([reader.read(), new Promise((done) => setTimeout(() => done(null), 5000))]);
  return { reader, text: got && got.value ? new TextDecoder().decode(got.value) : null };
}

test("the annex's live stream is passed on as it comes, not kept to its end", async () => {
  const { base, child } = await startServe();
  try {
    const r = await fetch(base + "/api/f/acme-web/live", { headers: { accept: "text/event-stream" } });
    assert.equal(r.status, 200);
    assert.match(r.headers.get("content-type"), /^text\/event-stream/);
    const { reader, text } = await firstChunk(r);
    assert.equal(text, 'event: hello\ndata: {"kind":"hello","at":1}\n\n', "the first event arrives while the stream stays open");
    await reader.cancel();
  } finally {
    child.kill();
  }
});

test("a reset's annex out of reach cuts the open stream and answers 502 for its time, then the program again", async () => {
  const { base, child } = await startServe();
  try {
    const r = await fetch(base + "/api/f/acme-web/live");
    const { reader } = await firstChunk(r);
    await fetch(base + "/fixture/reset", { method: "POST", body: JSON.stringify({ annex: { after: 0, for: 600, as: "down" } }) });
    const cut = await Promise.race([reader.read().then((x) => x.done, () => true), new Promise((done) => setTimeout(() => done(false), 5000))]);
    assert.equal(cut, true, "the stream open then is cut");
    const down = await fetch(base + "/api/f/acme-web/state");
    assert.equal(down.status, 502, "every call of the annex is out of reach");
    assert.match(await down.text(), /the fixture would not answer/);
    await new Promise((r) => setTimeout(r, 700));
    assert.equal((await fetch(base + "/api/f/acme-web/state")).status, 200, "and the program answers once its time is over");
  } finally {
    child.kill();
  }
});

test("a reset's refused stream answers the stream alone 403, for good, until the next reset", async () => {
  const { base, child } = await startServe();
  try {
    await fetch(base + "/fixture/reset", { method: "POST", body: JSON.stringify({ annex: { after: 0, as: "refused" } }) });
    const live = await fetch(base + "/api/f/acme-web/live");
    assert.equal(live.status, 403);
    assert.equal(typeof (await live.json()).error, "string");
    assert.equal((await fetch(base + "/api/f/acme-web/state")).status, 200, "the rest is read as before");
    await fetch(base + "/fixture/reset", { method: "POST", body: "{}" });
    const again = await fetch(base + "/api/f/acme-web/live");
    assert.equal(again.status, 200, "a reset without it ends it");
    await again.body.cancel();
  } finally {
    child.kill();
  }
});

test("a reset is a POST alone, and any other method keeps the annex's time as it was", async () => {
  const { base, child } = await startServe();
  try {
    await fetch(base + "/fixture/reset", { method: "POST", body: JSON.stringify({ annex: { after: 0, as: "refused" } }) });
    const got = await fetch(base + "/fixture/reset");
    assert.equal(got.status, 405, "a GET is not a reset");
    assert.equal(got.headers.get("allow"), "POST", "and the answer names the method that is");
    await got.body?.cancel();
    const put = await fetch(base + "/fixture/reset", { method: "PUT", body: "{}" });
    assert.equal(put.status, 405, "nor is a PUT");
    await put.body?.cancel();
    const live = await fetch(base + "/api/f/acme-web/live");
    assert.equal(live.status, 403, "the refusal the last reset asked still holds");
    await live.body?.cancel();
  } finally {
    child.kill();
  }
});

test("a reset the program does not take leaves the annex's time as it was", async () => {
  const { base, child } = await startServe(REFUSING);
  try {
    const reset = await fetch(base + "/fixture/reset", { method: "POST", body: JSON.stringify({ annex: { after: 0, as: "refused" } }) });
    assert.equal(reset.status, 422, "the program's answer is passed on");
    await reset.body?.cancel();
    const live = await fetch(base + "/api/f/acme-web/live");
    assert.equal(live.status, 200, "the refusal the reset asked is not taken");
    await live.body?.cancel();
  } finally {
    child.kill();
  }
});
