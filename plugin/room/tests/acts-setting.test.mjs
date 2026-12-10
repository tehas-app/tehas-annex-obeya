// The row follows the debug output setting in a reactive store, and takes
// only a button or link of its own page as the debug output press.
import test from "node:test";
import assert from "node:assert/strict";
import { JSDOM, NO_WINDOW, acts, openPage, fixture, settled, until } from "./acts-page.mjs";

test("turning the setting on and off draws every row again", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const solid = await import(new URL("../dist/view/solid.js", import.meta.url).href);
  const { d, ctx } = await openPage(fixture());
  const [state, setState] = solid.createStore({ needs: [], experimental: false });
  ctx.store = { state, actions: ctx.store.actions };
  acts.mountActs(ctx);
  const row = acts.actsRow(ctx, 455);
  d.getElementById("obeya-sheet").append(row);
  await acts.refreshActs(ctx);
  await settled();
  assert.doesNotMatch(row.textContent, /not there/);
  setState((s) => { s.experimental = true; });
  solid.flush();
  assert.ok(await until(() => /The debug output is not there\./.test(row.textContent), 1000), "on: " + row.textContent);
  setState((s) => { s.experimental = false; });
  solid.flush();
  assert.ok(await until(() => !/not there/.test(row.textContent), 1000), "off: " + row.textContent);
});

test("an answer that is not a button or a link of this page is not put in the row", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const { d, ctx } = await openPage(fixture());
  ctx.store.state.experimental = true;
  const other = new JSDOM("<!doctype html><body></body>").window.document;
  const mark = (e) => { e.setAttribute("data-probe", ""); return e; };
  let give = () => mark(d.createElement("div"));
  d.addEventListener("room:debug-press", (e) => { e.detail.press = give(); });
  const row = acts.actsRow(ctx, 455);
  d.getElementById("obeya-sheet").append(row);
  await acts.refreshActs(ctx);
  await settled();
  assert.equal(row.querySelectorAll("[data-probe]").length, 0, "a div went in");
  assert.match(row.textContent, /not there/);
  give = () => mark(other.createElement("button"));
  await acts.refreshActs(ctx);
  assert.equal(row.querySelectorAll("[data-probe]").length, 0, "another page's button went in");
  assert.match(row.textContent, /not there/);
  give = () => { const b = d.createElement("button"); b.className = "obeya-btn obeya-debug-btn"; b.textContent = "Debug output"; return b; };
  await acts.refreshActs(ctx);
  assert.equal(row.querySelectorAll(".obeya-debug-btn").length, 1);
});
