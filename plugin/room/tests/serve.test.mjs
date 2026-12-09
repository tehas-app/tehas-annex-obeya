// The serving half of the built fixture (built/serve.mjs): the proxy that
// carries the view's asks to the sample program, and the care the fixture
// owes its own pieces. These tests start serve.mjs for real, on a loopback
// port, against a stand-in program (tests/fixtures/sample-program.mjs) that
// answers with the address it was called on, so what the proxy forwards is
// visible. No network beyond 127.0.0.1, no clock beyond the waits here.
import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import test, { after } from "node:test";
import assert from "node:assert/strict";

const room = dirname(dirname(fileURLToPath(import.meta.url)));
const SERVE = join(room, "prototype", "oracle", "built", "serve.mjs");
const STUB = join(room, "tests", "fixtures", "sample-program.mjs");

/** Waits until `cond` holds, to the patience limit; true when it did. */
async function until(cond, ms = 10000) {
  const end = Date.now() + ms;
  while (!cond() && Date.now() < end) await new Promise((r) => setTimeout(r, 20));
  return cond();
}

/** Every serve.mjs this file started, each its own process group. */
const started = new Set();
/** The process group of every serve.mjs this file started, in order, ended or not. */
const groups = [];
/** The last serve.mjs startServe started, ended or not. */
let lastStarted = null;

/**
 * Ends a serve.mjs this file started and all it started in turn (its
 * process group), and resolves once it is gone: SIGTERM first, so the
 * fixture's own care runs, then SIGKILL past the patience. Safe to call
 * on a run that already ended.
 * @param {import("node:child_process").ChildProcess} child
 */
async function stopServe(child) {
  const gone = () => child.exitCode !== null || child.signalCode !== null;
  const signal = (sig) => {
    try {
      process.kill(-child.pid, sig);
    } catch {
      try { child.kill(sig); } catch { /* already gone */ }
    }
  };
  if (!gone()) {
    signal("SIGTERM");
    if (!(await until(gone, 5000))) signal("SIGKILL");
    await until(gone, 5000);
  }
  // The group may outlive its leader: what serve.mjs started goes too.
  try { process.kill(-child.pid, "SIGKILL"); } catch { /* none left */ }
  started.delete(child);
}

// Whatever a failed test left running goes with the file, so the runner,
// and the gate above it, always see this file end.
after(() => Promise.all([...started].map(stopServe)));
process.on("exit", () => {
  for (const child of started) {
    try { process.kill(-child.pid, "SIGKILL"); } catch { /* already gone */ }
  }
});

/**
 * Starts serve.mjs with the given environment over this process's own and
 * resolves once its stderr says where it serves: { base, child, lines, exit }.
 * The run names this process as its starter (OBEYA_SERVE_PARENT), so it
 * ends when this one is gone. The environment is merged over process.env
 * and that, so a setting is turned off by naming it empty, never by
 * leaving it out: an OBEYA_BIN of "" is "no binary" to serve.mjs, where a
 * missing one would be the gate's own again.
 * Every way out but a ready serve ends the run first. `opts.patience` is
 * how long to wait for the run to say where it serves, or to end.
 */
async function startServe(env, opts = {}) {
  const patience = opts.patience ?? 15000;
  const child = spawn(process.execPath, [SERVE], {
    env: { ...process.env, OBEYA_SERVE_PARENT: String(process.pid), ...env },
    stdio: ["ignore", "pipe", "pipe"],
    detached: true,
  });
  started.add(child);
  groups.push(child.pid);
  lastStarted = child;
  const lines = [];
  const exited = new Promise((done) => child.on("exit", (code, signal) => done({ code, signal })));
  child.stderr.setEncoding("utf8");
  child.stdout.setEncoding("utf8");
  let out = "";
  const grab = (s) => {
    out += s;
    for (const line of s.split("\n")) if (line.trim()) lines.push(line);
  };
  child.stderr.on("data", grab);
  child.stdout.on("data", grab);
  const SERVES = /the fixture serves (http:\/\/127\.0\.0\.1:[0-9]+)\/app\//;
  const m = await Promise.race([
    until(() => SERVES.test(out), Math.min(patience, 10000)).then(() => out.match(SERVES)),
    exited.then(() => null),
  ]);
  if (opts.expect === "ready") {
    if (!m) await stopServe(child);
    assert.ok(m, "serve.mjs said where it serves:\n" + out);
    return { base: m[1], child, lines, exited };
  }
  // serve.mjs says where it serves before it knows the program would not
  // start: a failing run is told by its end, waited for to the patience.
  const e = await Promise.race([exited, new Promise((done) => setTimeout(() => done(null), patience))]);
  if (e === null) await stopServe(child);
  assert.ok(e !== null, "serve.mjs neither served nor ended:\n" + out);
  assert.notEqual(e.code, 0, "a fixture that cannot start ends failed");
  started.delete(child);
  return { child, lines, exit: e, output: out };
}

test("the proxy forwards the whole address: path and query alike", async () => {
  const { base, child } = await startServe({ OBEYA_BIN: STUB }, { expect: "ready" });
  try {
    const r = await fetch(base + "/api/f/acme-web/search?q=track&in=chats");
    assert.equal(r.status, 200);
    const saw = await r.json();
    assert.equal(saw.url, "/api/f/acme-web/search?q=track&in=chats", "the query rides to the program, not only the path");
    const p = await (await fetch(base + "/api/f/acme-web/tickets?offset=50")).json();
    assert.equal(p.url, "/api/f/acme-web/tickets?offset=50", "paging keeps its offset");
    const reset = await (await fetch(base + "/fixture/reset", { method: "POST", body: '{"roll":"prepare"}' })).json();
    assert.equal(reset.url, "/fixture/reset", "the reset reaches the program");
    assert.equal(reset.method, "POST");
    assert.equal(reset.body, '{"roll":"prepare"}', "the reset carries its sample");
  } finally {
    await stopServe(child);
  }
});

test("the program that would not answer says 502; the relay's own silence stays status 0", async () => {
  // The two named outcomes, kept apart and told truly (fix 5): the proxy
  // answers 502 when the program is out of reach; the relay answers status
  // 0 only for a call it could not make at all (tests/f2.test.mjs).
  const { base, child } = await startServe({ OBEYA_BIN: STUB, OBEYA_STUB_DOWN: "1" }, { expect: "ready" });
  try {
    const r = await fetch(base + "/api/f/acme-web/state");
    assert.equal(r.status, 502, "a program that would not answer is told as a bad gateway");
    assert.match(await r.text(), /the fixture would not answer/);
  } finally {
    await stopServe(child);
  }
});

/** Whether a process is alive. @param {number} pid */
function alive(pid) {
  try {
    process.kill(pid, 0);
    return true;
  } catch {
    return false;
  }
}

/**
 * Runs `body` with the environment around this file naming the stand-in
 * program as OBEYA_BIN, as scripts/gate.sh exports the built binary, and
 * with a record the program writes if it ever starts. Ends the process
 * group of every serve.mjs `body` started when it is done, the program
 * in it too, so a failure here leaves nothing running; a pid the record
 * names is never signalled, as it may be another process's by then.
 * @param {(record: string) => Promise<void>} body
 */
async function underGate(body) {
  const from = groups.length;
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "obeya-serve-test-"));
  const record = path.join(dir, "record.json");
  const saved = { OBEYA_BIN: process.env.OBEYA_BIN, OBEYA_STUB_RECORD: process.env.OBEYA_STUB_RECORD };
  process.env.OBEYA_BIN = STUB;
  process.env.OBEYA_STUB_RECORD = record;
  try {
    await body(record);
  } finally {
    for (const [k, v] of Object.entries(saved)) {
      if (v === undefined) delete process.env[k];
      else process.env[k] = v;
    }
    for (const group of groups.slice(from)) {
      try { process.kill(-group, "SIGKILL"); } catch { /* none left */ }
    }
    fs.rmSync(dir, { recursive: true, force: true });
  }
}

test("a run without OBEYA_BIN says so plainly and builds nothing", async () => {
  // The gate and CI name the binary; this file must not start a cargo run
  // at test time, where a fetch could ride along unnoticed. The gate
  // exports OBEYA_BIN to this very process, and startServe merges it back,
  // so the run here names it empty ("no binary"), not merely left out:
  // underGate names one around it.
  await underGate(async (record) => {
    const { output } = await startServe({ OBEYA_BIN: "" }, {});
    assert.match(output, /OBEYA_BIN/, "the message names the setting it wants");
    assert.doesNotMatch(output, /Compiling|cargo/, "no build runs at test time");
    assert.ok(!fs.existsSync(record), "no program started though the environment around the test named one");
  });
});

test("a fixture that serves when it should have failed is ended, not left running", async () => {
  // startServe's failure path: the run it started must not outlive the
  // wait, or the test file never ends and the gate hangs on it.
  await underGate(async (record) => {
    await assert.rejects(startServe({ OBEYA_BIN: STUB }, { patience: 2000 }), /neither served nor ended/);
    const child = lastStarted;
    assert.ok(child && !alive(child.pid), "serve.mjs ended with the failed wait");
    // The program is spawned as serve.mjs starts, in its group; it may be
    // ended before it writes its record. If it wrote one, it is gone too.
    await new Promise((r) => setTimeout(r, 500));
    if (fs.existsSync(record)) {
      const { pid } = JSON.parse(fs.readFileSync(record, "utf8"));
      assert.ok(await until(() => !alive(pid), 5000), "the program ended with it");
    }
  });
});

test("an OBEYA_BIN that would not start fails by name, not by stack", async () => {
  const { output } = await startServe({ OBEYA_BIN: "/nonexistent/tehas-obeya" }, {});
  assert.match(output, /would not start/, "the failure is named");
  assert.doesNotMatch(output, /Unhandled 'error' event/, "no raw stack trace for the person reading the log");
});

test("the fixture ends the program and removes its state folder when it is stopped", async () => {
  // The kit stops the fixture with SIGTERM, as any service manager does:
  // the program and the scratch folder must go with it (fix 6), as the
  // file promises: "The program ends when this process does."
  const record = path.join(fs.mkdtempSync(path.join(os.tmpdir(), "obeya-serve-test-")), "record.json");
  const { base, child, exited } = await startServe({ OBEYA_BIN: STUB, OBEYA_STUB_RECORD: record }, { expect: "ready" });
  try {
    assert.match(base, /^http:\/\/127\.0\.0\.1:[0-9]+$/, "it served");
    await until(() => fs.existsSync(record));
    const stub = JSON.parse(fs.readFileSync(record, "utf8"));
    assert.ok(stub.pid > 0 && stub.state, "the program recorded its pid and its state folder");
    try {
      child.kill("SIGTERM");
    } catch {
      /* already gone */
    }
    const e = await Promise.race([
      exited,
      new Promise((done) => setTimeout(() => done(null), 10000)),
    ]);
    assert.ok(e !== null, "serve.mjs ended on SIGTERM");
    assert.ok(await until(() => {
      try { process.kill(stub.pid, 0); return false; } catch { return true; }
    }), "the sample program ended with its fixture: no orphan tehas-obeya");
    assert.ok(await until(() => !fs.existsSync(stub.state)), "the state folder went too");
  } finally {
    await stopServe(child);
    fs.rmSync(path.dirname(record), { recursive: true, force: true });
  }
});

test("underGate ends what its body started, never a pid the record merely names", async () => {
  // The record is the program's word about itself, read after the fact: a
  // pid in it may by then be another process's. The cleanup must reach
  // only what the test itself started.
  const decoy = spawn(process.execPath, ["-e", "setInterval(() => {}, 1000)"], { stdio: "ignore" });
  try {
    await underGate(async (record) => {
      fs.writeFileSync(record, JSON.stringify({ pid: decoy.pid, ppid: decoy.pid, argv: [], state: "" }));
    });
    // A killed child is a zombie until it is reaped, alive to a signal 0:
    // its own exit, heard here, is what tells.
    const ended = await until(() => decoy.exitCode !== null || decoy.signalCode !== null, 1000);
    assert.ok(!ended, "a process the test did not start lives on past underGate");
  } finally {
    decoy.kill("SIGKILL");
  }
});

test("the fixture ends at once when the process that started it is already gone", async () => {
  // A starter killed while serve.mjs boots is gone before serve.mjs could
  // look at it: the starter names itself in OBEYA_SERVE_PARENT, and a
  // fixture whose named starter is gone ends before it starts a program.
  const gone = spawn(process.execPath, ["-e", ""], { stdio: "ignore" });
  await new Promise((done) => gone.on("exit", done));
  assert.ok(!alive(gone.pid), "the named starter is gone");
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "obeya-serve-test-"));
  const record = path.join(dir, "record.json");
  try {
    const { output } = await startServe({ OBEYA_BIN: STUB, OBEYA_STUB_RECORD: record, OBEYA_SERVE_PARENT: String(gone.pid) }, { patience: 5000 });
    assert.match(output, /started it is gone/, "the fixture says why it ended");
    assert.doesNotMatch(output, /the fixture serves/, "it never served");
    assert.ok(!fs.existsSync(record), "no program started");
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test("the fixture ends when whatever started it is killed outright", async () => {
  // A kit run stopped by a signal, or a runner cut off by a timeout, gets
  // no chance to end the fixture it started: the fixture must notice its
  // parent is gone and end itself, and its program with it, or it serves
  // on with no one to stop it.
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "obeya-serve-test-"));
  const record = path.join(dir, "record.json");
  const parent = spawn(process.execPath, ["-e",
    `require("node:child_process").spawn(process.execPath, [${JSON.stringify(SERVE)}], { stdio: "ignore", env: { ...process.env, OBEYA_SERVE_PARENT: String(process.pid) } }); setInterval(() => {}, 1000);`], {
    env: { ...process.env, OBEYA_BIN: STUB, OBEYA_STUB_RECORD: record },
    stdio: "ignore",
    detached: true,
  });
  started.add(parent);
  try {
    let stub = null;
    assert.ok(await until(() => {
      try { stub = JSON.parse(fs.readFileSync(record, "utf8")); } catch { /* not yet */ }
      return stub;
    }), "the program started");
    parent.kill("SIGKILL");
    assert.ok(await until(() => !alive(stub.ppid), 10000), "serve.mjs ended with the process that started it");
    assert.ok(await until(() => !alive(stub.pid), 10000), "the program ended with it");
    assert.ok(await until(() => !fs.existsSync(stub.state)), "the state folder went too");
  } finally {
    await stopServe(parent);
    fs.rmSync(dir, { recursive: true, force: true });
  }
});
