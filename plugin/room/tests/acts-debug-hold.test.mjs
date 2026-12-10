// A debug output answer that holds a row, its own or another, counts as
// none even when it is placed nowhere: the row draws, says the press is not
// there, and no row ends up inside another.
import test from "node:test";
import assert from "node:assert/strict";
import { JSDOM, NO_WINDOW, acts, openPage, fixture, settled } from "./acts-page.mjs";

test("a link placed nowhere that holds the row is not put in it, and the row still draws", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const { d, ctx } = await openPage(fixture());
  ctx.store.state.experimental = true;
  const sheet = d.getElementById("obeya-sheet");
  const r0 = acts.actsRow(ctx, 455);
  sheet.append(r0);
  await acts.refreshActs(ctx);
  await settled();
  r0.remove();
  await settled();
  const a = d.createElement("a");
  let give = false;
  d.addEventListener("room:debug-press", (e) => { if (give) e.detail.press = a; });
  const p = acts.refreshActs(ctx);
  const row = acts.actsRow(ctx, 455);
  a.append(row);
  give = true;
  let err = null;
  try { await p; } catch (e) { err = e; }
  assert.equal(err, null, "drawing threw: " + (err && err.message));
  assert.equal(a.parentNode, null, "the link was moved out of where it was");
  assert.ok(a.contains(row), "the row left the link");
  assert.equal(row.hidden, false);
  assert.match(row.textContent, /The debug output is not there\./);
});

test("a link placed nowhere that holds another row is put in no row", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const { d, ctx } = await openPage(fixture());
  ctx.store.state.experimental = true;
  const sheet = d.getElementById("obeya-sheet");
  const r0 = acts.actsRow(ctx, 455);
  sheet.append(r0);
  await acts.refreshActs(ctx);
  await settled();
  const a = d.createElement("a");
  const r2 = acts.actsRow(ctx, 455);
  a.append(r2);
  d.addEventListener("room:debug-press", (e) => { e.detail.press = a; });
  const bad = [];
  const on = (e) => bad.push(e);
  process.on("unhandledRejection", on);
  try {
    d.dispatchEvent(new d.defaultView.Event("room:debug-ready"));
    await settled();
    await settled();
    assert.equal(bad.length, 0, "drawing threw: " + bad.map(String).join("|"));
    assert.equal(r0.contains(a), false, "the first row took a link that holds another row");
    assert.equal(r0.contains(r2), false, "one row is inside another");
    assert.equal(r0.hidden, false);
    assert.match(r0.textContent, /The debug output is not there\./);
  } finally {
    process.off("unhandledRejection", on);
  }
});
