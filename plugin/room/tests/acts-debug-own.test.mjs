// The debug output press a row puts in is one no other place holds: a press
// already in another row, or one that holds the row itself, counts as none.
import test from "node:test";
import assert from "node:assert/strict";
import { JSDOM, NO_WINDOW, acts, openPage, fixture, settled } from "./acts-page.mjs";

test("one press given to two rows stays in the first, and the second says it is not there", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const { d, ctx } = await openPage(fixture());
  ctx.store.state.experimental = true;
  const one = d.createElement("button");
  one.className = "obeya-btn obeya-debug-btn";
  one.textContent = "Debug output";
  d.addEventListener("room:debug-press", (e) => { e.detail.press = one; });
  const sheet = d.getElementById("obeya-sheet");
  const r1 = acts.actsRow(ctx, 455);
  sheet.append(r1);
  await acts.refreshActs(ctx);
  await settled();
  assert.ok(r1.contains(one), "the first row has the press");
  const r2 = acts.actsRow(ctx, 455);
  sheet.append(r2);
  await settled();
  await settled();
  assert.ok(r1.contains(one), "the second row took the first row's press");
  assert.match(r2.textContent, /The debug output is not there\./);
  await acts.refreshActs(ctx);
  assert.ok(r1.contains(one), "the first row lost its press on a new drawing");
});

test("an answer that holds the row is not put in it, and the row still draws", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const { w, d, ctx } = await openPage(fixture());
  ctx.store.state.experimental = true;
  const a = d.getElementById("obeya-sheet").appendChild(d.createElement("a"));
  d.addEventListener("room:debug-press", (e) => { e.detail.press = a; });
  const bad = [];
  const on = (e) => bad.push(e);
  process.on("unhandledRejection", on);
  try {
    const row = acts.actsRow(ctx, 455);
    a.append(row);
    await acts.refreshActs(ctx);
    await settled();
    await settled();
    assert.equal(bad.length, 0, "drawing threw: " + bad.map(String).join("|"));
    assert.equal(row.hidden, false);
    assert.match(row.textContent, /The debug output is not there\./);
  } finally {
    process.off("unhandledRejection", on);
  }
  void w;
});
