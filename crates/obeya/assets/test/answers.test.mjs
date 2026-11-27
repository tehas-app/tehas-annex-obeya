// What the page's sources answer, read into what the models take
// (obeya-answers.js): a status that means nothing or "cannot be read now" is
// data, so a view says so in place.
import { test } from "node:test";
import assert from "node:assert/strict";
import { RELEASES, STATE, TICKETS, VIEW, factory, noReleases, pinNumber, pinOf, plannedOf, unreadable, viewOf, why } from "../obeya-answers.js";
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
  assert.deepEqual(factory(down, null), { tickets: null, leftOut: undefined, placesUnread: undefined, readable: false, releases: null, releasesError: "The releases are not made yet.", noReleases: "" });
  assert.deepEqual(factory({ tickets: [{ n: 1 }] }, RELEASES[502](null)), { tickets: [{ n: 1 }], leftOut: undefined, placesUnread: undefined, readable: true, releases: null, releasesError: DOWN, noReleases: "" });
  // The tickets industry could not read pass on as they came (OB-66).
  const left = [{ issue: 437, why: "a" }];
  assert.deepEqual(factory({ tickets: [], left_out: left }, null).leftOut, left);
  // Tickets read beside releases that were not say so (OB-57).
  assert.equal(factory({ tickets: [], places_unread: true }, null).placesUnread, true);
  assert.deepEqual(factory(null, null).tickets, null);
  const slots = { slots: [{ slot: "current", units: [] }], basis: "b", release: null };
  assert.deepEqual(factory(null, slots).releases, { places: [{ slot: "current", work: [] }], asOf: "b", release: null, leftOut: undefined });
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
  const empty = { slots: [], basis: "b", release: null };
  assert.deepEqual([factory(null, empty).releases, factory(null, empty).releasesError], [{ places: [], asOf: "b", release: null, leftOut: undefined }, ""]);
  for (const body of [{}, { basis: "b" }, { slots: null }, { slots: "none" }]) {
    const f = factory(null, /** @type {any} */ (body));
    assert.deepEqual([f.releases, f.releasesError], [null, DOWN], JSON.stringify(body));
  }
});

test("a ticket's view, or nothing to show when it cannot be read", () => {
  const none = { log: [], ask: null, acts: [], sent: null, stages: null, detail: null, answers: null, answersWhy: null };
  assert.deepEqual(viewOf({ title: "x" }, 7), { view: { title: "x", issue: 7, ...none }, down: false });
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

// Industry's fields are read here alone (industry-fields-pages), into the
// names the models read (obeya-types.d.ts).
test("the releases as the page reads them: each place's work, a unit's pin as it came, named by its key", () => {
  const unit = (pin, more = {}) => ({ pin, title: "t", fixed: false, frozen: false, urgent: false, pinned: false, tickets: [{ issue: 1, title: "a", stage: "open", urgent: false, chosen: false }], ...more });
  const body = { basis: "b7", release: { minor: null, patch: null }, slots: [
    { slot: "current", number: 3, title: "0.8 Hirvi", version: "0.8.0", open: 1, cap: null, units: [unit({ issue: 440 })] },
    { slot: "next", number: 4, title: "0.9 Ilves", version: null, open: 2, cap: 10, units: [unit({ epic: 421 }, { frozen: true })] }] };
  const r = /** @type {any} */ (factory(null, body).releases);
  assert.deepEqual(Object.keys(r), ["places", "asOf", "release", "leftOut"]);
  // The tickets industry left out pass on as they came, in their order (OB-66).
  const left = [{ issue: 452, why: "b" }, { issue: 437, why: "a" }];
  assert.deepEqual(/** @type {any} */ (factory(null, { ...body, left_out: left }).releases).leftOut, left);
  assert.equal(r.asOf, "b7");
  assert.deepEqual(r.release, body.release);
  assert.deepEqual(r.places.map((x) => [x.slot, x.number, x.title, x.version, x.open, x.cap, "units" in x]), [["current", 3, "0.8 Hirvi", "0.8.0", 1, null, false], ["next", 4, "0.9 Ilves", null, 2, 10, false]]);
  assert.deepEqual(r.places.map((x) => x.work.map((u) => [u.key, u.epic, u.pin, u.frozen])), [[["t440", null, { issue: 440 }, false]], [["e421", 421, { epic: 421 }, true]]]);
  // An Auto release plan reads the same way: its board's units by their key, the board it was made from.
  const plan = plannedOf({ moved: 2, urgent: 1, plan: { basis: "b7", moves: [], board: { next: [{ pin: { epic: 421 }, tickets: [] }], backlog: [] } } });
  assert.deepEqual(plan, { board: { next: [{ pin: { epic: 421 }, key: "e421", epic: 421, tickets: [] }], backlog: [] }, asOf: "b7", moved: 2, urgent: 1 });
  // A pin written for a move names its ticket or its epic.
  assert.deepEqual([pinOf(431), pinOf(421, true), pinNumber({ issue: 431 }), pinNumber({ epic: 421 })], [{ issue: 431 }, { epic: 421 }, 431, 421]);
});

test("a ticket's view as the page reads it: the logbook, the millwright, the press not acted on, the progress and the question", () => {
  const ask = { question: "Merge or wait?", options: ["Merge", "Wait"], answers: true };
  const log = [{ at: 1, kind: "opened", who: "bea" }];
  const stages = [{ key: "line", name: "In line", mark: "now", fact: { text: "2nd" } }], detail = { at: 0, tone: "line", rows: [] };
  const answers = [{ label: "Yes", choice: "option:1" }];
  const v = /** @type {any} */ (viewOf({ issue: 431, title: "x", logbook: log, millwright: { ask, acts: [{ what: "Merged #12" }] }, pending: { kind: "answer", choice: "option:1", stale: false },
    progress: { stages, detail }, question: { answers, why: "Not yet" } }, 431).view);
  for (const k of ["logbook", "millwright", "pending", "progress", "question"]) assert.equal(k in v, false, k);
  assert.deepEqual([v.log, v.ask, v.acts, v.sent, v.stages, v.detail, v.answers, v.answersWhy],
    [log, { question: "Merge or wait?", options: ["Merge", "Wait"] }, ["Merged #12"], { kind: "answer", choice: "option:1", stale: false }, stages, detail, answers, "Not yet"]);
  // The millwright's options only where a comment would answer it (B10); a press with no kind that reads, and parts that do not read, draw nothing.
  const off = /** @type {any} */ (viewOf({ issue: 431, logbook: "x", millwright: { ask: { ...ask, answers: false } }, pending: { kind: 7 }, progress: { stages: "x" }, question: {} }, 431).view);
  assert.deepEqual([off.log, off.ask, off.acts, off.sent, off.stages, off.detail, off.answers, off.answersWhy], [[], { question: "Merge or wait?", options: [] }, [], null, null, null, [], null]);
});
