// The stamp the page hands the models (obeya-parts.render.js, Local's
// stamp): industry writes RFC 3339 and always ends it with Z, so a stamp
// with its zone is read as it is, and one missing, unreadable or without a
// zone is null, never read in the browser's own zone. The library reads
// the document when it loads, so a bare one stands in for it.
import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.document = /** @type {any} */ ({ createTreeWalker: () => ({}), createElement: () => ({ content: { textContent: "" }, innerHTML: "" }) });

const { stamp } = await import("../obeya-parts.render.js");

test("a stamp from industry: read with its zone, null without one", () => {
  assert.equal(stamp("2026-11-18T11:48:00Z"), 1795002480000);
  assert.equal(stamp("2026-11-18T13:48:00+02:00"), 1795002480000);
  assert.equal(stamp("2026-11-18T06:48:00.000-05:00"), 1795002480000);
  for (const at of [null, "", "soon", "2026-11-18T11:48:00", "2026-11-18", "2026-13-45T99:00:00Z", "Z"]) assert.equal(stamp(at), null, String(at));
});
