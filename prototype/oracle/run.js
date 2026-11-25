// The oracle: runs the scenarios in scenarios.js through a driver.
//
// By default the driver is driver-prototype.js: the prototype,
// ../index.html, in jsdom. With --built, the program is built and started in
// fixture mode on a free port (serve-built.js), and driver-built.js runs the
// same scenarios against it. With OBEYA_BASE_URL set, driver-built.js runs
// them against a fixture already serving at that address.
// Each scenario gets a fresh page; any page error fails it.
//
// Run: npm install && npm test (from this folder), and npm run test:built.
// `npm test -- board` runs only the scenarios whose name holds "board".
// Exits 1 on any failure.

import { scenarios } from "./scenarios.js";

const args = process.argv.slice(2);
if (args.includes("--built") && !process.env.OBEYA_BASE_URL) {
  const { startFixture } = await import("./serve-built.js");
  process.env.OBEYA_BASE_URL = await startFixture();
}
const driver = process.env.OBEYA_BASE_URL ? await import("./driver-built.js") : await import("./driver-prototype.js");
console.log("The oracle on the " + driver.name + (process.env.OBEYA_BASE_URL ? " at " + process.env.OBEYA_BASE_URL : "") + "\n");

const only = args.find((a) => a !== "--built") || "";
const built = !!process.env.OBEYA_BASE_URL;
const chosen = scenarios.filter((s) => s.name.includes(only));
let failed = 0, notBuilt = 0;
/** The failures of the scenario running now. @type {string[]} */
let fails = [];
// A step a scenario did not wait for that fails later is that scenario's
// failure, by its name, never one that ends the run.
process.on("unhandledRejection", (e) => { fails.push("threw, unawaited: " + (e instanceof Error ? e.name + ": " + e.message : String(e))); });
for (const s of chosen) {
  // A design shown in the prototype only: said, not run, on the built Obeya.
  if (built && s.built === false) { notBuilt++; console.log("not built  " + s.name + " (designed in the prototype only)"); continue; }
  fails = [];
  const mine = fails;
  const check = (what, ok) => { if (!ok) mine.push(what); };
  let p = null;
  try {
    p = await driver.load("/");
    await s.run(p, check);
  } catch (e) { mine.push("threw: " + (e instanceof Error ? e.name + ": " + e.message : String(e))); }
  finally {
    if (p) {
      for (const e of p.errors) mine.push("page error: " + e);
      try { p.close(); } catch (e) { mine.push("would not close: " + e.message); }
    }
  }
  failed += mine.length ? 1 : 0;
  console.log((mine.length ? "FAIL " : "ok   ") + s.name + (mine.length ? "\n       " + mine.join("\n       ") : ""));
}
const ran = chosen.length - notBuilt, rest = notBuilt ? "; " + notBuilt + " designed in the prototype only, not built" : "";
console.log((failed ? "\n" + failed + " of " + ran + " scenarios failed" : "\nall " + ran + " scenarios pass") + rest);
process.exit(failed ? 1 : 0);
