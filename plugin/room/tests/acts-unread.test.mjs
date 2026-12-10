// What the actions row cannot read it says, and offers no press on it: the
// releases, the tickets, a ticket's stage and its view are never guessed
// nor taken from an older answer.
import test from "node:test";
import assert from "node:assert/strict";
import { JSDOM, NO_WINDOW, acts, TICKETS, SLOTS, VIEWS, T, openPage, fixture, ok, LOST, until, settled, shown } from "./acts-page.mjs";

const PLACES_UNREAD = "The releases cannot be read now.";
const DOWN = "Cannot read the factory now.";
const label = (p) => (p.t === "unread" ? p.said : p.t === "rel" ? "Release" : p.t === "ships" ? "Ships with epic #" + p.epic + " in " + p.in : p.t);

test("releases that cannot be read are said in the release's place, never a guess", (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  for (const slots of [null, []]) {
    const box = acts.pressesOf({ n: 455, view: VIEWS[455], tickets: TICKETS, slots }, false).map(label);
    assert.ok(!box.includes("Release"), "no release select with nothing to choose: " + box);
    assert.ok(box.includes(PLACES_UNREAD), JSON.stringify(slots) + ": " + box);
    const sheet = acts.pressesOf({ n: 424, view: VIEWS[424], tickets: TICKETS, slots }, true).map(label);
    assert.ok(!sheet.some((x) => /^Ships with/.test(x)), "no slot's name as a release: " + sheet);
    assert.ok(sheet.includes(PLACES_UNREAD), sheet.join("|"));
  }
  assert.equal(acts.shipsOf(TICKETS.find((x) => x.n === 424), null), null);
  assert.equal(acts.shipsOf(TICKETS.find((x) => x.n === 424), []), null);
  const epic = acts.pressesOf({ n: 415, view: VIEWS[415], tickets: TICKETS, slots: null }, false).map(label);
  assert.deepEqual(epic, [PLACES_UNREAD], "an epic's place unread is said");
});

test("a factory that plans no releases is an empty plan, not one that cannot be read", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const labels = TICKETS.map((x) => ({ ...x, release: null }));
  const { d, ctx } = await openPage(fixture((m, p) => (p === "/releases" ? { ok: false, status: 404, body: { said: "This factory plans no releases.", planned: false } } : p === "/tickets" ? ok({ tickets: labels }) : null)));
  const row = acts.actsRow(ctx, 455);
  d.getElementById("obeya-sheet").append(row);
  await until(() => !row.hidden);
  await settled();
  assert.deepEqual(shown(row), ["Hold", "Move to the front", "Close ticket"]);
});

test("tickets that cannot be read offer no press from an older answer", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  assert.deepEqual(acts.pressesOf({ n: 455, view: VIEWS[455], tickets: null, slots: SLOTS }, false).map(label), [DOWN]);
  let lost = false;
  const { d, ctx } = await openPage(fixture((m, p) => (lost && (p === "/tickets" || p === "/releases") ? LOST : null)));
  const row = acts.actsRow(ctx, 455);
  d.getElementById("obeya-sheet").append(row);
  await acts.refreshActs(ctx);
  assert.deepEqual(shown(row), ["Prioritize", "Hold", "Move to the front", "Release[3]", "Close ticket"]);
  lost = true;
  await acts.refreshActs(ctx);
  assert.equal(row.querySelector("select"), null, "no release select from what could not be read");
  assert.deepEqual(shown(row), [DOWN]);
  assert.equal(row.hidden, false, "and the row says it");
});

test("a stage nobody gives offers nothing that hangs on it", (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const tickets = [T(455, null, { tryIt: { url: "https://uat.example/" } })];
  const ps = acts.pressesOf({ n: 455, view: { ...VIEWS[455], stage: undefined }, tickets, slots: SLOTS }, false).map(label);
  assert.deepEqual(ps, ["hold", "act", "close"], "industry's own presses only: " + ps);
});

test("a view that cannot be read says so; a ticket the annex has no open one of shows nothing", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const lostPage = await openPage(fixture((m, p) => (p === "/t/455/view" ? LOST : null)));
  acts.mountActs(lostPage.ctx);
  const row = lostPage.d.getElementById("obeya-presses");
  await until(() => !row.hidden);
  assert.deepEqual(shown(row), [DOWN]);
  const gonePage = await openPage(fixture((m, p) => (p === "/t/455/view" ? { ok: false, status: 404, body: { error: "No such open ticket." } } : null)));
  acts.mountActs(gonePage.ctx);
  await until(() => gonePage.asked.some(([, p]) => p === "/t/455/view"));
  await settled();
  assert.equal(gonePage.d.getElementById("obeya-presses").hidden, true);
});
