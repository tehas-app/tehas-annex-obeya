// A ticket view's row put in the page after its first answer landed is
// read again then; a row moved inside the page is only drawn again.
import test from "node:test";
import assert from "node:assert/strict";
import { JSDOM, NO_WINDOW, acts, openPage, fixture, settled, until, ok, VIEWS, CLOSE } from "./acts-page.mjs";

const HELD = { stage: "queue", actions: [{ kind: "top", text: "Move to the front", enabled: true }, { kind: "hold", text: "Hold", enabled: false, why: "It is on hold." }, CLOSE()] };
const holdOf = (row) => [...row.querySelectorAll("button")].find((b) => b.textContent === "Hold");

test("a row read before it was put in the page is read again when it goes in", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  let view = VIEWS[455];
  const { d, ctx, asked } = await openPage(fixture((m, p) => (p === "/t/455/view" ? ok(view) : null)));
  const row = acts.actsRow(ctx, 455);
  await settled();
  view = HELD;
  const before = asked.filter(([, p]) => p === "/t/455/view").length;
  d.getElementById("obeya-sheet").append(row);
  await until(() => holdOf(row)?.disabled, 1000);
  assert.ok(asked.filter(([, p]) => p === "/t/455/view").length > before, "no read on its way in");
  assert.equal(holdOf(row)?.disabled, true, "a held ticket still offers Hold");
});

test("a row moved inside the page is drawn again with no read", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const { d, ctx, asked } = await openPage(fixture());
  const sheet = d.getElementById("obeya-sheet");
  const a = sheet.appendChild(d.createElement("div"));
  const b = sheet.appendChild(d.createElement("div"));
  const row = acts.actsRow(ctx, 455);
  a.append(row);
  await acts.refreshActs(ctx);
  await settled();
  const before = asked.length;
  for (let i = 0; i < 20; i++) {
    (i % 2 ? a : b).append(row);
    await new Promise((r) => setTimeout(r, 0));
  }
  await settled();
  assert.equal(asked.length - before, 0, "reads for 20 moves");
  assert.equal(row.hidden, false);
  assert.ok(holdOf(row));
});

test("a row taken out and put back later is still read again", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  let view = VIEWS[455];
  const { d, ctx } = await openPage(fixture((m, p) => (p === "/t/455/view" ? ok(view) : null)));
  const sheet = d.getElementById("obeya-sheet");
  const row = acts.actsRow(ctx, 455);
  sheet.append(row);
  await acts.refreshActs(ctx);
  await settled();
  row.remove();
  await settled();
  view = HELD;
  sheet.append(row);
  assert.equal(await until(() => holdOf(row)?.disabled, 1000), true);
});
