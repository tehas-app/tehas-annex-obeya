// The ticket view's pinned presses: the row fills the pin through the
// view's seam, found by name.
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

test("the row fills the ticket view's pin through the view's seam, found by name", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const fills = [];
  const s = seams({ pinActions: (fill) => fills.push(fill), ticketChanged: () => {}, reloadChat: () => {} });
  const { d, ctx } = await openPage(fixture(), "t/424?view=ticket");
  acts.mountActs(ctx, s.find);
  await until(() => fills.length);
  assert.equal(fills.length, 1, "the row gives the pin one fill");
  const row = d.createElement("div");
  row.className = "obeya-t-actions obeya-in-sheet";
  fills[0](424, row);
  await until(() => row.children.length >= 5);
  assert.deepEqual(shown(row), ["Prioritize", "Hold", "Ships with epic #421 in 0.9", "Open preview", "Open the pull request", "Close ticket"]);
  assert.equal(row.hidden, false, "and shows it once it holds a press");
});
