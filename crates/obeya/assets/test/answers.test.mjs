// What the page's sources answer, read into what the models take
// (obeya-answers.js): a status that means nothing or "cannot be read now" is
// data, so a view says so in place.
import { test } from "node:test";
import assert from "node:assert/strict";
import { RELEASES, TICKETS, VIEW, factory, unreadable, viewOf, why } from "../obeya-answers.js";
import { DOWN } from "../obeya-text.js";

test("a factory that cannot be read now has no tickets and says so", () => {
  const down = TICKETS[502](JSON.stringify({ error: "Obeya cannot reach the factory's records just now. Try again soon." }));
  assert.deepEqual(factory(down, null), { tickets: null, readable: false, releases: null, releasesError: "The releases are not made yet." });
  assert.deepEqual(factory({ tickets: [{ n: 1 }] }, RELEASES[502]("")), { tickets: [{ n: 1 }], readable: true, releases: null, releasesError: DOWN });
  assert.deepEqual(factory(null, null).tickets, null);
  const slots = { slots: [{ slot: "current" }] };
  assert.equal(factory(null, slots).releases, slots);
  assert.equal(factory(null, { error: "The releases have not been read yet." }).releasesError, "The releases have not been read yet.");
});

test("a ticket's view, or nothing to show when it cannot be read", () => {
  assert.deepEqual(viewOf({ title: "x" }, 7), { view: { title: "x", issue: 7 }, down: false });
  assert.deepEqual(viewOf(VIEW[404]("{}"), 7), { view: null, down: true });
  assert.equal(why({ error: "Said." }), "Said.");
  assert.equal(why(null), DOWN);
  assert.equal(unreadable("").down, true);
});
