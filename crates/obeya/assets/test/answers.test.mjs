// What the page's sources answer, read into what the models take
// (obeya-answers.js): a status that means nothing or "cannot be read now" is
// data, so a view says so in place.
import { test } from "node:test";
import assert from "node:assert/strict";
import { RELEASES, STATE, TICKETS, VIEW, factory, noReleases, unreadable, viewOf, why } from "../obeya-answers.js";
import { DOWN } from "../obeya-text.js";
import { readFileSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

// Industry's recorded 2xx answer for releases not read yet (tests/industry-samples).
const UNREAD = JSON.parse(readFileSync(join(dirname(fileURLToPath(import.meta.url)), "..", "..", "tests", "industry-samples", "releases.unread.json"), "utf8"));

const NONE = "This factory plans no releases.";

test("a factory that plans no releases is an empty plan, not one that cannot be read (#13)", () => {
  const said = noReleases({ error: NONE, planned: false });
  assert.deepEqual(said, { none: NONE });
  const f = factory({ tickets: [] }, said);
  assert.deepEqual([f.releases, f.releasesError, f.noReleases, f.readable], [null, "", NONE, true]);
  // Any other 404 is a factory Obeya cannot read now.
  assert.deepEqual(noReleases({ error: "There is no Obeya here." }), { down: true, error: "There is no Obeya here." });
  assert.equal(factory(null, noReleases(null)).releasesError, DOWN);
  assert.equal(RELEASES[404], noReleases);
});

test("a factory that cannot be read now has no tickets and says so", () => {
  const down = TICKETS[502]({ error: "Obeya cannot reach the factory's records just now. Try again soon." });
  assert.deepEqual(factory(down, null), { tickets: null, readable: false, releases: null, releasesError: "The releases are not made yet.", noReleases: "" });
  assert.deepEqual(factory({ tickets: [{ n: 1 }] }, RELEASES[502](null)), { tickets: [{ n: 1 }], readable: true, releases: null, releasesError: DOWN, noReleases: "" });
  assert.deepEqual(factory(null, null).tickets, null);
  const slots = { slots: [{ slot: "current" }] };
  assert.equal(factory(null, slots).releases, slots);
  assert.equal(factory(null, UNREAD.body).releasesError, UNREAD.body.error);
});

test("a 2xx without its tickets is unreadable, never an empty board", () => {
  const empty = factory({ tickets: [], generatedAt: null }, null);
  assert.deepEqual([empty.tickets, empty.readable], [[], true]);
  for (const body of [{}, { generatedAt: null }, { tickets: null }, { tickets: "none" }]) {
    const f = factory(/** @type {any} */ (body), null);
    assert.deepEqual([f.tickets, f.readable], [null, false], JSON.stringify(body));
  }
});

test("a 2xx without its slots is unreadable, never empty", () => {
  const empty = { slots: [], basis: "b" };
  assert.deepEqual([factory(null, empty).releases, factory(null, empty).releasesError], [empty, ""]);
  for (const body of [{}, { basis: "b" }, { slots: null }, { slots: "none" }]) {
    const f = factory(null, /** @type {any} */ (body));
    assert.deepEqual([f.releases, f.releasesError], [null, DOWN], JSON.stringify(body));
  }
});

test("a ticket's view, or nothing to show when it cannot be read", () => {
  assert.deepEqual(viewOf({ title: "x" }, 7), { view: { title: "x", issue: 7 }, down: false });
  assert.deepEqual(viewOf(VIEW[404]({}), 7), { view: null, down: true });
  assert.equal(why({ error: "Said." }), "Said.");
  assert.equal(why(null), DOWN);
  assert.equal(unreadable(null).down, true);
});

test("every status that is not 2xx is shown in place, as the page did before the feeds", () => {
  const no = { error: "Your account cannot read this factory's repository." };
  for (const status of [400, 401, 403, 500, 502, 503, 599]) {
    assert.equal(factory(TICKETS[status](no), null).readable, false, "tickets " + status);
    assert.equal(VIEW[status](no).down, true, "view " + status);
  }
  assert.equal(factory(null, RELEASES[403](no)).releasesError, DOWN);
  for (const status of [200, 204, 399, 600]) assert.equal(Object.hasOwn(TICKETS, status), false);
  // /state: the server's sentence, and a 401 left to the sign-in.
  assert.deepEqual(STATE[500]({ error: "The store could not be read." }), { down: true, error: "The store could not be read." });
  assert.deepEqual(STATE[401](null), { down: true, signIn: true });
});
