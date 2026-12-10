// The one gate decision about a finished oracle run: what it costs, and
// what to report. The pages step of .github/workflows/check.yml and the
// pages step of scripts/gate.sh both capture everything the oracle
// printed, stdout and stderr together, into a log, and hand that log,
// the mode and the oracle's own exit code here, so the two files decide
// the same way. Enforced, the run costs the oracle's own exit code.
// Disabled, a run that printed its totals passes whatever the totals
// say, but a run that printed no totals line never ran, and fails: a
// disabled oracle is not a missing one, and a broken setup (the fixture
// would not start, the plugin was not built, a config error, a throw)
// is not an oracle that ran and disagreed. The kit's own refusal (its
// REFUSED lines) fails either way. As a CLI the script takes
// `node oracle-gate.mjs <mode> <rc> <log-file>`: the disabled report
// goes to stdout, a failure's plain message to stderr, and the exit
// code is the decision. The decision itself is the pure function below.
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";

const VALUES = ["enforced", "disabled"];
// The totals line the oracle's kit prints when its scenarios have run,
// the same two shapes the old greps matched in both gate files.
const TOTALS = /^([0-9]+ of [0-9]+ scenarios failed|all [0-9]+ scenarios pass)/;

/**
 * What a finished oracle run costs, and what to report about it.
 * Pure: no files, no clock, no network.
 * @param {"enforced" | "disabled"} mode the enforcement setting's word
 * @param {number} rc the oracle's own exit code
 * @param {string} text everything the oracle printed, stdout and stderr
 * @returns {{ exitCode: number, report: string, failure: string | null }}
 *   the exit code the gate takes, the lines for the step summary, and
 *   the plain message for a failure, if any
 */
export function outcome(mode, rc, text) {
  const lines = text.split(/\r?\n/);
  const refused = lines.filter((line) => line.startsWith("REFUSED "));
  if (refused.length) {
    return { exitCode: 1, report: "", failure: "the oracle's kit refused to run: " + refused.join("; ") };
  }
  if (mode === "enforced") {
    return { exitCode: rc, report: "", failure: null };
  }
  const totals = lines.filter((line) => TOTALS.test(line));
  if (totals.length === 0) {
    return { exitCode: 1, report: "", failure: "the oracle did not run: it printed no totals line" };
  }
  const fails = lines.filter((line) => line.startsWith("FAIL "));
  const report = ["", "Prototype oracle, declared disabled: reported, not enforced.", ...totals, ...fails].join("\n") + "\n";
  return { exitCode: 0, report, failure: null };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [mode, rcArg, logPath] = process.argv.slice(2);
  if (!VALUES.includes(mode) || !/^\d+$/.test(rcArg ?? "") || !logPath) {
    console.error("usage: node oracle-gate.mjs <enforced|disabled> <rc> <log-file>");
    process.exit(1);
  }
  const { exitCode, report, failure } = outcome(
    /** @type {"enforced" | "disabled"} */ (mode),
    Number(rcArg),
    readFileSync(logPath, "utf8"),
  );
  if (report) process.stdout.write(report);
  if (failure) console.error(failure);
  process.exit(exitCode);
}
