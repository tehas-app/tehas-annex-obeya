// A ticket view's row read before the view puts it in its pin is drawn all
// the same: the view places a row only once it holds a press.
import test from "node:test";
import assert from "node:assert/strict";
import { JSDOM, NO_WINDOW, acts, openPage, fixture, ok, until, settled, shown } from "./acts-page.mjs";

/** A finder with the seams given, and a record of each lookup and call. */
function seams(given) {
  const calls = [];
  const looked = [];
  const find = async (name) => {
    looked.push(name);
    const fn = given[name];
    return fn ? (...args) => { calls.push([name, ...args]); return fn(...args); } : null;
  };
  return { find, calls, looked };
}

/** console.error's lines while `fn` runs. */
async function errors(fn) {
  const said = [];
  const quiet = console.error;
  console.error = (...a) => said.push(a.map(String).join(" "));
  try {
    await fn();
  } finally {
    console.error = quiet;
  }
  return said;
}

test("a ticket view's row read before it is in the page is drawn, so the view can put it in", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const { ctx } = await openPage(fixture(), "t/431?view=ticket");
  // Nothing has read #431 yet: the row's first read lands while it is out.
  const row = acts.actsRow(ctx, 431);
  await settled();
  await until(() => row.children.length);
  assert.ok(row.children.length > 0, "the row holds its presses before it is placed");
  assert.ok(shown(row).includes("Try again"));
});
