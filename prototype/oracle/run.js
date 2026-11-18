// The oracle: runs the scenarios in scenarios.js through a driver.
//
// With OBEYA_BASE_URL unset, the driver is driver-prototype.js: the
// prototype, ../index.html, in jsdom. With it set, driver-built.js runs the
// same scenarios against a built Obeya in fixture mode at that address.
// Each scenario gets a fresh page; any page error fails it.
//
// Run: npm install && npm test (from this folder). `npm test -- board` runs
// only the scenarios whose name holds "board". Exits 1 on any failure.

import { scenarios } from "./scenarios.js";

const driver = process.env.OBEYA_BASE_URL
  ? await import("./driver-built.js").catch(() => {
    console.error("driver-built.js is not here yet: the built Obeya cannot be checked.");
    process.exit(1);
  })
  : await import("./driver-prototype.js");

const only = process.argv[2] || "";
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
