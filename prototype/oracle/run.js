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
const chosen = scenarios.filter((s) => s.name.includes(only));
let failed = 0;
for (const s of chosen) {
  const p = await driver.load("/");
  const fails = [];
  const check = (what, ok) => { if (!ok) fails.push(what); };
  try { await s.run(p, check); } catch (e) { fails.push("threw: " + e.message); }
  for (const e of p.errors) fails.push("page error: " + e);
  p.close();
  failed += fails.length ? 1 : 0;
  console.log((fails.length ? "FAIL " : "ok   ") + s.name + (fails.length ? "\n       " + fails.join("\n       ") : ""));
}
console.log(failed ? "\n" + failed + " of " + chosen.length + " scenarios failed" : "\nall " + chosen.length + " scenarios pass");
process.exit(failed ? 1 : 0);
