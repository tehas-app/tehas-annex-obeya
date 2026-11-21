// The change card's runs of lines, and its head (obeya-edit.model.js).
import { test } from "node:test";
import assert from "node:assert/strict";
import { headOf, lines } from "../obeya-edit.model.js";

const WAS = "## What\n\nTicket page shows who asked.\n\n## Done when\n\nIt works the way it is described here.";

test("edit: a changed line is taken out and the new one put in, the rest kept", () => {
  const now = WAS.replace("It works the way it is described here.", "The page also says when they asked.");
  assert.deepEqual(lines(WAS, now), [
    { kind: "same", lines: ["## What", "", "Ticket page shows who asked.", "", "## Done when", ""] },
    { kind: "out", lines: ["It works the way it is described here."] },
    { kind: "in", lines: ["The page also says when they asked."] },
  ]);
});

test("edit: lines added and removed keep their order", () => {
  assert.deepEqual(lines("a\nb\nc", "a\nc\nd"), [
    { kind: "same", lines: ["a"] }, { kind: "out", lines: ["b"] }, { kind: "same", lines: ["c"] }, { kind: "in", lines: ["d"] },
  ]);
  assert.deepEqual(lines("a", "a"), [{ kind: "same", lines: ["a"] }]);
});

test("edit: a very long text is shown all out, then all in", () => {
  const big = Array.from({ length: 600 }, (_, i) => "line " + i).join("\n");
  const runs = lines(big, big + "\nmore");
  assert.deepEqual(runs.map((r) => r.kind), ["out", "in"]);
});

test("edit: the head says where the change stands", () => {
  assert.equal(headOf(443, "open"), "Proposed change to #443 · not changed yet");
  assert.equal(headOf(443, "made"), "Changed");
  assert.equal(headOf(443, "replaced"), "Replaced by a later proposal");
  assert.equal(headOf(443, "stale"), "Not changed: #443's text changed since this was proposed");
});
