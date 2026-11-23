// Industry's sample of its stream's event envelopes (events.envelopes.sse,
// copied by tests/industry-samples/refresh.sh) through the kit's raise, as
// the page hands it each one the server passes on (D30). A field industry
// adds to an envelope, or a name the kit does not list, fails here rather
// than as an event the page drops quietly.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const { events, names, raise } = await import("../kit/events.js");

const SAMPLE = join(dirname(fileURLToPath(import.meta.url)), "..", "..", "tests", "industry-samples", "events.envelopes.sse");

/** Each event of the stream, as a reader of server-sent events sees it. */
function eventsOf(/** @type {string} */ sse) {
  /** @type {{ event: string, data: string }[]} */
  const out = [];
  for (const block of sse.split("\n\n")) {
    let event = "message";
    /** @type {string[]} */
    const data = [];
    for (const line of block.split("\n")) {
      const [field, ...rest] = line.split(":");
      const value = rest.join(":").replace(/^ /, "");
      if (field === "event") event = value;
      else if (field === "data") data.push(value);
    }
    if (data.length) out.push({ event, data: data.join("\n") });
  }
  return out;
}

test("the kit's raise accepts every envelope of industry's stream, as it came", () => {
  const all = eventsOf(readFileSync(SAMPLE, "utf8"));
  const envelopes = all.filter((e) => names.includes(e.event));
  assert.deepEqual(envelopes.map((e) => e.event), ["cycle.started", "cycle.parked", "cycle.ended", "factory.limit-changed", "factory.limit-changed"]);
  // The stream's other events are industry's hints to Obeya, never raised.
  assert.deepEqual(all.filter((e) => !names.includes(e.event)).map((e) => e.event), ["queue"]);
  for (const { event, data } of envelopes) {
    const envelope = JSON.parse(data);
    assert.equal(envelope.event, event, "named as its envelope's event");
    /** @type {unknown[]} */
    const heard = [];
    const hear = (/** @type {Event} */ e) => { heard.push(/** @type {CustomEvent} */ (e).detail); };
    events.addEventListener(`tehas:${event}`, hear);
    try {
      raise(envelope);
    } finally {
      events.removeEventListener(`tehas:${event}`, hear);
    }
    assert.equal(heard.length, 1, `${event} ${envelope.key}: raised once`);
    assert.equal(heard[0], envelope, `${event} ${envelope.key}: the envelope itself`);
    assert.equal(JSON.stringify(heard[0]), data, `${event} ${envelope.key}: byte for byte`);
  }
});
