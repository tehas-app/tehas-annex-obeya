// The stamp the page hands the models (obeya-parts.render.js, Local's
// stamp): industry writes RFC 3339 and always ends it with Z, so a stamp
// of that shape whose date and time exist is read with its zone, and any
// other is null: never read in the browser's own zone, never rolled over. The library reads
// the document when it loads, so a bare one stands in for it.
import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.document = /** @type {any} */ ({ createTreeWalker: () => ({}), createElement: () => ({ content: { textContent: "" }, innerHTML: "" }) });

const { stamp } = await import("../obeya-parts.render.js");

test("a stamp from industry: read with its zone, null without one", () => {
  assert.equal(stamp("2026-11-18T11:48:00Z"), 1795002480000);
  assert.equal(stamp("2026-11-18T13:48:00+02:00"), 1795002480000);
  assert.equal(stamp("2026-11-18T06:48:00.000-05:00"), 1795002480000);
  assert.equal(stamp("2026-11-18 11:48:00.250z"), 1795002480250);
  assert.equal(stamp("2024-02-29T00:00:00Z"), Date.UTC(2024, 1, 29));
  assert.equal(stamp("1970-01-01T00:00:00Z"), 0, "the epoch is a time, not a missing one");
  // Missing, words, no zone, a date that does not exist (never rolled over
  // into the next month or day), an offset out of range, and the legacy
  // forms each engine reads its own way: null.
  for (const at of [null, "", "soon", "Z", "2026-11-18T11:48:00", "2026-11-18", "2026-13-45T99:00:00Z", "2026-02-30T00:00:00Z", "2025-02-29T00:00:00Z",
    "2026-04-31T12:00:00Z", "2026-11-18T24:00:00Z", "2026-11-18T11:60:00Z", "2026-11-18T11:48:00+24:00", "Nov 18 2026 11:48 +02:00", "Wed, 18 Nov 2026 11:48:00 GMT+0200",
    "2026-11-18T11:48:00+0200"]) assert.equal(stamp(at), null, String(at));
});
