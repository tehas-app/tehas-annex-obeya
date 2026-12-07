// The product's own timings, read from the prototype, for the few waits
// that are about time: a hold that lifts after HOLD, the tour that opens
// LAG.short after a first sign-in, industry's stream that comes back after
// REACH.out, and the sample news that moves tickets on at fixed moments. A
// wait on one of these takes its deadline from here, so it follows the
// product when the product's constant changes. The server keeps its own
// values beside these (fixture.rs, link.rs), read below where a wait is
// about the server's steps. The pages the built Obeya served were ripped
// out for the 2.0 alpha line; their side of these reads went with them.

import fs from "node:fs";

const PAGE = fs.readFileSync(new URL("../index.html", import.meta.url), "utf8");

/** @param {RegExp} re @param {string} what */
function read(re, what) {
  const m = re.exec(PAGE);
  if (!m) throw new Error("the prototype no longer says " + what);
  return m[1];
}

/** How long a card is held before it lifts (ms). */
export const HOLD = Number(read(/const HOLD = (\d+)\b/, "how long a hold takes"));

/** The prototype's lags (ms): `short` is how long after loading the tour opens. */
export const LAG = JSON.parse(read(/const LAG = (\{[^}]*\})/, "its lags").replace(/(\w+):/g, "\"$1\":"));

/**
 * Industry's stream out of reach (ms): `backoff` is the server's first wait
 * before it asks again, and `out` how long the sample stays out of reach.
 */
export const REACH = JSON.parse(read(/const REACH = (\{[^}]*\})/, "how long its stream stays out of reach").replace(/(\w+):/g, "\"$1\":"));

/**
 * The seconds a constant of the built server says in `re`, as ms, which
 * fails closed when the source no longer says it.
 * @param {string} path below `crates/` @param {RegExp} re @param {string} what
 */
function readServer(path, re, what) {
  const text = fs.readFileSync(new URL("../../crates/" + path, import.meta.url), "utf8");
  const n = Number((re.exec(text) || [])[1]);
  if (!n) throw new Error("the built " + what + " is unsaid in " + path);
  return n * 1000;
}

/**
 * How long the built page waits for industry's stream to come back (ms),
 * from the built server's own steps (the stream's policy, the industry
 * adapter's `link.rs`, OB-77g): it asks again after FIRST_WAIT, each wait
 * twice the last up to its cap, until an ask comes after the fixture's
 * outage of REACH.out; the stream must then stay open for STEADY, and one
 * more STEADY is the margin. The prototype keeps its own REACH.out.
 */
export const REACH_BUILT = (() => {
  const LINK = "adapters/src/industry/link.rs";
  const first = readServer(LINK, /const FIRST_WAIT: Duration = Duration::from_secs\((\d+)\)/, "first wait");
  const steady = readServer(LINK, /const STEADY: Duration = Duration::from_secs\((\d+)\)/, "steady time");
  const cap = readServer(LINK, /const LONGEST: Duration = Duration::from_secs\((\d+)\)/, "longest wait");
  let at = 0, wait = first;
  while (at < REACH.out) { at += wait; wait = Math.min(wait * 2, cap); }
  return { clear: at + steady, wait: at + 2 * steady };
})();

/**
 * How long a page waits for the tour's stylesheet before it opens without
 * it (ms). The built page and its tour module were ripped out for the 2.0
 * alpha line; the prototype tour asks for no stylesheet wait, so this is
 * nothing beside the prototype's own lags.
 */
export const TOUR_SHEET = 0;

/** The sample news, as [ms after the start, ticket, stage]. */
export const NEWS = /** @type {[number, number, string][]} */ (JSON.parse(read(/const NEWS = (\[\[.*?\]\]);/, "its sample news")));

/** When the sample news moves ticket `n` to `stage` (ms after the start). @param {number} n @param {string} stage */
export function newsAt(n, stage) {
  const step = NEWS.find(([, k, s]) => k === n && s === stage);
  if (!step) throw new Error("the sample news never moves #" + n + " to " + stage);
  return step[0];
}
