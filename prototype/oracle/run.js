// The oracle: runs the scenarios in scenarios.js through the prototype
// driver, driver-prototype.js: the prototype, ../index.html, in jsdom.
// The pages the built Obeya served were ripped out for the 2.0 alpha line:
// the shell that shows the work is industry's, and the oracle on the built
// pages went with them (issue 476 carries the stream's retirement that
// still waits). The prototype is the design the built line must answer to.
// Each scenario gets a fresh page; any page error fails it.
//
// Run: npm install && npm test (from this folder).
// `npm test -- board` runs only the scenarios whose name holds "board".
// Exits 1 on any failure.

import { AsyncLocalStorage } from "node:async_hooks";
import { scenarios } from "./scenarios.js";

const args = process.argv.slice(2);
const driver = await import("./driver-prototype.js");
console.log("The oracle on the " + driver.name + "\n");

const only = args.find((a) => !a.startsWith("--")) || "";
const chosen = scenarios.filter((s) => s.name.includes(only));
let failed = 0;
/** @typedef {{ name: string, fails: string[], counted: boolean }} Run */
/** The scenario each step belongs to, carried by the async context it was started in. @type {AsyncLocalStorage<Run>} */
const running = new AsyncLocalStorage();
/** @param {unknown} e */
const said = (e) => e instanceof Error ? e.name + ": " + e.message : String(e);
// A step a scenario did not wait for that fails later is that scenario's
// failure, by its name, never one that ends the run. The context names the
// scenario that started the step, whichever is running when it fails; one
// already reported ok is then counted as failed.
process.on("unhandledRejection", (e) => {
  const r = running.getStore();
  const why = "threw, unawaited: " + said(e);
  if (r && !r.counted) { r.fails.push(why); return; }
  if (!r || !r.fails.length) failed++;
  r?.fails.push(why);
  console.log("FAIL " + (r ? r.name + ", after it was counted" : "outside any scenario") + "\n       " + why);
});
for (const s of chosen) {
  /** @type {Run} */
  const mine = { name: s.name, fails: [], counted: false };
  const check = (what, ok) => { if (!ok) mine.fails.push(what); };
  await running.run(mine, async () => {
    let p = null;
    try {
      p = await driver.load("/");
      await s.run(p, check);
    } catch (e) { mine.fails.push("threw: " + said(e)); }
    finally {
      if (p) {
        for (const e of p.errors) mine.fails.push("page error: " + e);
        try { p.close(); } catch (e) { mine.fails.push("would not close: " + e.message); }
      }
    }
  });
  // A rejection already settled is reported before the scenario is counted.
  await new Promise((r) => setImmediate(r));
  mine.counted = true;
  failed += mine.fails.length ? 1 : 0;
  console.log((mine.fails.length ? "FAIL " : "ok   ") + s.name + (mine.fails.length ? "\n       " + mine.fails.join("\n       ") : ""));
}
console.log(failed ? "\n" + failed + " of " + chosen.length + " scenarios failed" : "\nall " + chosen.length + " scenarios pass");
process.exit(failed ? 1 : 0);
