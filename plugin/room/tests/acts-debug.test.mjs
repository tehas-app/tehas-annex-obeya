// The ticket's debug output press is another part's: the row asks for it
// by name at its end, once a drawing, and says so when it is not there.
import test from "node:test";
import assert from "node:assert/strict";
import { JSDOM, NO_WINDOW, acts, openPage, fixture, settled, shown } from "./acts-page.mjs";

const debugIn = (row) => [...row.querySelectorAll(".obeya-debug-btn")];

test("the debug output press is asked for once per drawing and goes last on a ticket's row", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const { w, d, ctx } = await openPage(fixture());
  ctx.store.state.experimental = true;
  const calls = [];
  d.addEventListener("room:debug-press", (e) => {
    calls.push(e.detail.n);
    const b = d.createElement("button");
    b.className = "obeya-btn obeya-debug-btn";
    b.textContent = "Debug output";
    e.detail.press = b;
  });
  const row = acts.actsRow(ctx, 455);
  d.getElementById("obeya-sheet").append(row);
  await acts.refreshActs(ctx);
  await settled();
  const before = calls.length;
  await acts.refreshActs(ctx);
  assert.equal(calls.length, before + 1, "one ask for one drawing");
  assert.ok(calls.every((n) => n === 455));
  assert.equal(debugIn(row).length, 1);
  const kids = [...row.children].filter((k) => !k.matches(".obeya-more"));
  assert.ok(kids[kids.length - 1].matches(".obeya-debug-btn"), "last: " + shown(row).join("|"));
  void w;
});

test("with the setting on and no part to answer, the row says the debug output is not there", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const { d, ctx } = await openPage(fixture());
  ctx.store.state.experimental = true;
  const row = acts.actsRow(ctx, 455);
  d.getElementById("obeya-sheet").append(row);
  await acts.refreshActs(ctx);
  await settled();
  assert.equal(debugIn(row).length, 0);
  assert.match(row.textContent, /The debug output is not there\./);
});

test("with the setting off the row has neither the press nor the line", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const { d, ctx } = await openPage(fixture());
  const row = acts.actsRow(ctx, 455);
  d.getElementById("obeya-sheet").append(row);
  await acts.refreshActs(ctx);
  await settled();
  assert.equal(debugIn(row).length, 0);
  assert.doesNotMatch(row.textContent, /debug output/i);
});

test("rows drawn before the debug part was there draw again once it says it is ready", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const { w, d, ctx } = await openPage(fixture());
  ctx.store.state.experimental = true;
  const row = acts.actsRow(ctx, 455);
  d.getElementById("obeya-sheet").append(row);
  await acts.refreshActs(ctx);
  await settled();
  assert.equal(debugIn(row).length, 0);
  d.addEventListener("room:debug-press", (e) => {
    const b = d.createElement("button");
    b.className = "obeya-btn obeya-debug-btn";
    b.textContent = "Debug output";
    e.detail.press = b;
  });
  d.dispatchEvent(new w.CustomEvent("room:debug-ready"));
  await settled();
  assert.equal(debugIn(row).length, 1);
  assert.doesNotMatch(row.textContent, /not there/);
});
