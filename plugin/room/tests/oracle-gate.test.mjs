// The laws of the oracle's gate decision: the one script that tells the
// pages step of .github/workflows/check.yml and the pages step of
// scripts/gate.sh what a finished oracle run costs. The logs below are
// stubs standing for everything the oracle printed, stdout and stderr
// together: the totals line is the proof that scenarios ran at all, so a
// broken setup that printed none cannot pass as a disabled oracle.
import { spawnSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";
import assert from "node:assert/strict";
import { outcome } from "../scripts/oracle-gate.mjs";

const room = dirname(dirname(fileURLToPath(import.meta.url)));
const SCRIPT = join(room, "scripts", "oracle-gate.mjs");

const PASS = "oracle: starting\n\nall 115 scenarios pass; 88 designed in the prototype only\n";
const DIFFERENCE = "\n2 of 115 scenarios failed\nFAIL the board opens on the built pages\nFAIL the chat sends on the built pages\n";
const BROKEN = "Error: the fixture ended (1): the fixture: build the room plugin first\n";

test("enforced costs the run the oracle's own exit code", () => {
  assert.equal(outcome("enforced", 0, PASS).exitCode, 0);
  assert.equal(outcome("enforced", 1, DIFFERENCE).exitCode, 1);
});

test("disabled passes a run that reported its totals, whatever they say", () => {
  assert.equal(outcome("disabled", 0, PASS).exitCode, 0);
  const failed = outcome("disabled", 1, DIFFERENCE);
  assert.equal(failed.exitCode, 0, "an oracle that ran and disagreed still passes as disabled");
  assert.ok(failed.report.includes("2 of 115 scenarios failed"), "the totals go to the report");
  assert.ok(failed.report.includes("FAIL the chat sends on the built pages"), "the failing names go to the report");
});

test("disabled fails a run that printed no totals line: the oracle did not run", () => {
  const broken = outcome("disabled", 1, BROKEN);
  assert.equal(broken.exitCode, 1);
  assert.match(broken.failure ?? "", /the oracle did not run/, "a plain message says why");
  assert.equal(outcome("disabled", 0, "").exitCode, 1, "not even an exit code of 0 excuses no totals");
});

test("the totals are reported once, not twice", () => {
  const { report } = outcome("disabled", 0, PASS);
  assert.equal(report.split("all 115 scenarios pass").length - 1, 1);
});

test("a refused kit fails in both modes", () => {
  const log = "REFUSED kit/poll.js differs from its hash\n";
  assert.equal(outcome("disabled", 0, log).exitCode, 1);
  assert.equal(outcome("enforced", 0, log).exitCode, 1);
});

/** Run the CLI on a stub log; returns the spawn result. */
function runCli(mode, rc, text) {
  const dir = mkdtempSync(join(tmpdir(), "obeya-gate-"));
  try {
    const log = join(dir, "oracle.log");
    writeFileSync(log, text);
    return spawnSync(process.execPath, [SCRIPT, mode, String(rc), log], { encoding: "utf8" });
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

test("the CLI fails a disabled run whose stub oracle printed no totals line", () => {
  const run = runCli("disabled", 1, BROKEN);
  assert.notEqual(run.status, 0, "a broken setup must not pass as disabled");
  assert.match(run.stderr, /the oracle did not run/, "the plain message reaches the step log");
});

test("the CLI passes a disabled run whose stub oracle printed its totals", () => {
  const run = runCli("disabled", 0, PASS);
  assert.equal(run.status, 0, run.stderr);
  assert.ok(run.stdout.includes("all 115 scenarios pass"), "the totals go to stdout, for the step summary");
});

test("the CLI keeps the oracle's exit code while enforced", () => {
  const run = runCli("enforced", 1, DIFFERENCE);
  assert.equal(run.status, 1);
});

test("the CLI refuses a usage it was not given", () => {
  assert.notEqual(runCli("off", 0, PASS).status, 0, "a mode outside the two words is refused");
});
