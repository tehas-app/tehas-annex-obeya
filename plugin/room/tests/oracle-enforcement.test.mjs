// The laws of the oracle's enforcement setting: the reader's words, and the
// sync check's two modes. The setting is dev only, so its file lives with
// the oracle's scenarios and never enters the release pack: the pack is
// made from plugin/room/dist/ alone, and scripts/pack-release_test.sh holds
// it there, refusing any prototype, node_modules or tests under dist/.
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";
import assert from "node:assert/strict";
import { enforcement } from "../scripts/oracle-enforcement.mjs";
import { drift, syncCheck } from "../scripts/vocabulary.mjs";

const room = dirname(dirname(fileURLToPath(import.meta.url)));
const VIEW = join(room, "src", "view");
const READER = join(room, "scripts", "oracle-enforcement.mjs");
const temp = () => mkdtempSync(join(tmpdir(), "obeya-enforcement-"));
/** A test double that keeps what the check reported. */
const recorder = () => ({
  /** @type {string[]} */
  lines: [],
  /** @param {string} message */
  diagnostic(message) { this.lines.push(message); },
});

/** Run fn in a fresh temporary folder, removed after. */
function inTemp(fn) {
  const dir = temp();
  try {
    fn(dir);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

test("a missing setting file reads disabled", () => {
  inTemp((dir) => assert.equal(enforcement(dir), "disabled"));
});

test("the words enforced and disabled read as themselves", () => {
  for (const word of ["enforced", "disabled"]) {
    inTemp((dir) => {
      writeFileSync(join(dir, "enforcement"), word + "\n");
      assert.equal(enforcement(dir), word);
    });
  }
});

test("any other word is an error that names the file", () => {
  inTemp((dir) => {
    writeFileSync(join(dir, "enforcement"), "on\n");
    assert.throws(
      () => enforcement(dir),
      (e) => e instanceof Error && e.message.includes(join(dir, "enforcement")),
      "the error must name the file it refused to read",
    );
  });
});

// The reader trims the file: whitespace around the word is the writing of
// the same setting, anything else is refused and names the file. These laws
// pin the edges the asks name, so a loosening cannot pass unnoticed.
test("whitespace around the word is ignored", () => {
  for (const [written, word] of [
    ["enforced\r\n", "enforced"],
    ["disabled   \n", "disabled"],
    ["  enforced  \r\n", "enforced"],
  ]) {
    inTemp((dir) => {
      writeFileSync(join(dir, "enforcement"), written);
      assert.equal(enforcement(dir), word, JSON.stringify(written) + " is the same setting");
    });
  }
});

test("an empty file, a second word and a wrong case are refused, naming the file", () => {
  for (const written of ["", "enforced disabled\n", "Disabled\n"]) {
    inTemp((dir) => {
      writeFileSync(join(dir, "enforcement"), written);
      assert.throws(
        () => enforcement(dir),
        (e) => e instanceof Error && e.message.includes(join(dir, "enforcement")),
        JSON.stringify(written) + " is not the setting, and the error names the file",
      );
    });
  }
});

test("the CLI prints the word, and exits non zero on a bad one", () => {
  inTemp((dir) => {
    writeFileSync(join(dir, "enforcement"), "enforced\n");
    const good = spawnSync(process.execPath, [READER, dir], { encoding: "utf8" });
    assert.equal(good.status, 0, good.stderr);
    assert.equal(good.stdout, "enforced\n", "the CLI prints the word alone");
    writeFileSync(join(dir, "enforcement"), "on\n");
    const bad = spawnSync(process.execPath, [READER, dir], { encoding: "utf8" });
    assert.notEqual(bad.status, 0, "a bad word must exit non zero, so the gate files' `|| exit 1` fires");
    assert.ok(bad.stderr.includes("enforced or disabled") && bad.stderr.includes(join(dir, "enforcement")),
      "the failure names the setting and the file: " + bad.stderr);
  });
});

test("the committed setting reads disabled", () => {
  assert.equal(enforcement(join(room, "prototype", "oracle")), "disabled");
});

// A temporary prototype that carries no names drifts from the real view:
// the check runs against it in both modes, with the setting file in the
// same folder, as the reader only needs the folder it was given.
test("a drift fails the sync check while the oracle is enforced", () => {
  inTemp((dir) => {
    writeFileSync(join(dir, "index.html"), "<!doctype html><html></html>\n");
    writeFileSync(join(dir, "enforcement"), "enforced\n");
    const t = recorder();
    assert.throws(
      () => syncCheck(t, { prototypeDir: dir, oracleDir: dir, viewDir: VIEW }),
      /built-only names/,
    );
    assert.deepEqual(t.lines, [], "enforced fails with the assertion, not with reports");
  });
});

test("a drift passes and reports the names while the oracle is disabled", () => {
  inTemp((dir) => {
    writeFileSync(join(dir, "index.html"), "<!doctype html><html></html>\n");
    writeFileSync(join(dir, "enforcement"), "disabled\n");
    const missing = drift(dir, VIEW);
    assert.ok(missing.length > 0, "a nameless prototype must drift from the real view");
    const summary = join(dir, "summary.md");
    const t = recorder();
    const reported = syncCheck(t, { prototypeDir: dir, oracleDir: dir, viewDir: VIEW, summaryPath: summary });
    assert.deepEqual(reported, missing);
    assert.deepEqual(t.lines, missing.map((name) => "prototype sync drift: " + name),
      "every drift name is reported, once, and nothing fails");
    const text = readFileSync(summary, "utf8");
    assert.ok(text.includes("Prototype sync: " + missing.length + " drift names (oracle disabled)"),
      "the step summary carries the short section: " + text);
    for (const name of missing) {
      assert.ok(text.includes("\n- " + name + "\n"),
        "the step summary carries every drift name, not only the count: " + text);
    }
  });
});
