// What the annex sends that does not read offers no press and throws
// nothing, and only a ticket's number goes into a press's address.
import test from "node:test";
import assert from "node:assert/strict";
import { JSDOM, NO_WINDOW, acts, TICKETS, SLOTS, openPage, fixture, ok, settled, shown } from "./acts-page.mjs";

test("a view whose presses are not a list offers no press, says it cannot read, and throws nothing", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const { d, ctx } = await openPage(fixture((m, p) => (p === "/t/431/view" ? ok({ stage: "queue", actions: "x", progress: { detail: { rows: "y" } } }) : null)));
  const row = acts.actsRow(ctx, 431);
  d.getElementById("obeya-sheet").append(row);
  await acts.refreshActs(ctx);
  await settled();
  assert.equal(row.querySelectorAll("button:not(.obeya-more-btn)").length, 0, shown(row).join("|"));
  assert.match(row.textContent, /Cannot read the factory now\./);
  assert.doesNotThrow(() => acts.pressesOf({ n: 431, view: { stage: "review", actions: "x", progress: { detail: { rows: [7, null] } } }, tickets: TICKETS, slots: SLOTS }, true));
});

test("an epic's blueprint asks only for its tickets' numbers", (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const tickets = [{ n: 1, stage: "queue" }, { n: "../x", stage: "queue" }, { n: 2.5, stage: "queue" }];
  const plan = acts.planOf({ n: 9, parts: [1, "../x", 2.5] }, (k) => tickets.find((x) => x.n === k));
  assert.deepEqual(plan.parts, [1]);
});
