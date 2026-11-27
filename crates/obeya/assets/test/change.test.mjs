import { test } from "node:test";
import assert from "node:assert/strict";
import { note } from "../obeya-change.js";

const was = { stage: "Running", release: "current", hold: false, acts: 0 };

test("a press made in this window says nothing", () => {
  assert.equal(note({ n: 440, was, now: { ...was, stage: "In review" }, here: true, there: false }), null);
  assert.equal(note({ releases: true, here: true, there: false }), null);
});

test("who changed it: the factory, the millwright, someone, or the person elsewhere", () => {
  assert.equal(note({ n: 440, was, now: { ...was, stage: "In review" }, here: false, there: false }), "#440 moved to In review, by the factory.");
  assert.equal(note({ n: 440, was: { acts: 1 }, now: { acts: 2 }, here: false, there: false }), "#440 changed, by the millwright.");
  assert.equal(note({ n: 440, was, now: { ...was, release: "next" }, here: false, there: false }), "#440 moved to another release, by someone.");
  assert.equal(note({ n: 440, was, now: { ...was, hold: true }, here: false, there: false }), "#440 is on hold, by someone.");
  assert.equal(note({ n: 440, was, now: { ...was, stage: "Stopped" }, here: false, there: true }), "#440 moved to Stopped, by you, in another window.");
  assert.equal(note({ releases: true, here: false, there: false }), "The milestones changed, by someone. They are read again.");
});

test("nothing the person sees changed: nothing to say", () => {
  assert.equal(note({ n: 440, was, now: { ...was }, here: false, there: false }), null);
});

test("another person is never named", () => {
  for (const c of [{ n: 1, was, now: { ...was, release: "x" } }, { n: 1, was, now: { ...was, hold: true } }, { releases: true }]) {
    const t = note({ ...c, here: false, there: false }) || "";
    assert.match(t, /by (someone|the millwright|the factory)\./);
    assert.doesNotMatch(t, /@/);
  }
});

test("releases that cannot be read are no move to another release (OB-57)", () => {
  // A refresh that cannot read the releases leaves every ticket in none.
  const lost = { ...was, release: null };
  assert.equal(note({ n: 440, was, now: lost, unread: true, here: false, there: false }), null);
  assert.equal(note({ n: 440, was, now: lost, unread: true, here: false, there: true }), null);
  // What else changed is still said.
  assert.equal(note({ n: 440, was, now: { ...lost, stage: "In review" }, unread: true, here: false, there: false }), "#440 moved to In review, by the factory.");
  assert.equal(note({ n: 440, was, now: { ...lost, hold: true }, unread: true, here: false, there: false }), "#440 is on hold, by someone.");
  assert.equal(note({ n: 440, was, now: lost, here: false, there: false }), "#440 moved to another release, by someone.");
});

test("releases read again after they could not be read are no move either (OB-115)", () => {
  // The news that brings the releases back gives every ticket its slot again.
  const lost = { ...was, release: null };
  assert.equal(note({ n: 440, was: lost, now: was, wasUnread: true, here: false, there: false }), null);
  // What else changed in that news is still said.
  assert.equal(note({ n: 440, was: lost, now: { ...was, stage: "In review" }, wasUnread: true, here: false, there: false }), "#440 moved to In review, by the factory.");
  assert.equal(note({ n: 440, was: lost, now: { ...was, hold: true }, wasUnread: true, here: false, there: false }), "#440 is on hold, by someone.");
  // Once both sides are read, a move is a move again.
  assert.equal(note({ n: 440, was, now: { ...was, release: "next" }, wasUnread: false, here: false, there: false }), "#440 moved to another release, by someone.");
});
