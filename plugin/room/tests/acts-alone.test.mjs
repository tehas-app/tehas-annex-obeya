// A ticket row whose only item is the line that the debug output is not
// there still shows: a missing part is never silent.
import test from "node:test";
import assert from "node:assert/strict";
import { JSDOM, NO_WINDOW, acts, openPage, fixture, settled, ok, T, TICKETS } from "./acts-page.mjs";

const SHIPPED = (m, p) => (p === "/tickets" ? ok({ tickets: [...TICKETS, T(460, "ship")] }) : p === "/t/460/view" ? ok({ stage: "ship", actions: [] }) : null);

test("a shipped ticket with the setting on and no debug part shows the row with the line", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const { d, ctx } = await openPage(fixture(SHIPPED));
  ctx.store.state.experimental = true;
  const row = acts.actsRow(ctx, 460);
  d.getElementById("obeya-sheet").append(row);
  await acts.refreshActs(ctx);
  await settled();
  assert.match(row.textContent, /The debug output is not there\./);
  assert.equal(row.hidden, false, "the line is in a hidden row");
});

test("the same shipped ticket with the setting off shows no row", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const { d, ctx } = await openPage(fixture(SHIPPED));
  const row = acts.actsRow(ctx, 460);
  d.getElementById("obeya-sheet").append(row);
  await acts.refreshActs(ctx);
  await settled();
  assert.equal(row.hidden, true);
});
