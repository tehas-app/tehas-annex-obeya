// A ticket view's row is drawn whenever it is put in the page, however
// late, and read again when it comes back.
import test from "node:test";
import assert from "node:assert/strict";
import { JSDOM, NO_WINDOW, acts, VIEWS, CLOSE, openPage, fixture, ok, until, shown } from "./acts-page.mjs";

const HELD = { stage: "queue", actions: [{ kind: "top", text: "Move to the front", enabled: true }, { kind: "hold", text: "Hold", enabled: false, why: "#455 is on hold." }, CLOSE()] };
const holdOf = (row) => [...row.querySelectorAll("button")].find((b) => b.textContent === "Hold");
const reads = (asked, n) => asked.filter(([, p]) => p === "/t/" + n + "/view").length;

/** The page's timers run at once: a wait of any length on the page's clock is over in a moment. */
const quick = (w) => {
  w.setTimeout = (fn) => setTimeout(fn, 0);
};

test("a ticket view's row put in the page long after it was made is drawn", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const { w, d, ctx } = await openPage(fixture());
  quick(w);
  const row = acts.actsRow(ctx, 455);
  // Long enough for any wait on the page's clock to have ended.
  await new Promise((r) => setTimeout(r, 1500));
  d.getElementById("obeya-sheet").append(row);
  await until(() => !row.hidden, 500);
  assert.equal(row.hidden, false);
  assert.ok(shown(row).includes("Hold"), shown(row).join("|"));
});

test("a row let go while out of the page is taken back and read again when it is put in, however late", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  let held = false;
  const { w, d, ctx, asked } = await openPage(fixture((m, p) => (p === "/t/455/view" ? ok(held ? HELD : VIEWS[455]) : null)));
  quick(w);
  const row = acts.actsRow(ctx, 455);
  await acts.refreshActs(ctx);
  await new Promise((r) => setTimeout(r, 1500));
  d.getElementById("obeya-sheet").append(row);
  await until(() => !row.hidden, 500);
  assert.equal(holdOf(row)?.disabled, false);
  row.remove();
  await acts.refreshActs(ctx);
  const before = reads(asked, 455);
  held = true;
  d.getElementById("obeya-sheet").append(row);
  await until(() => holdOf(row)?.disabled, 500);
  assert.ok(reads(asked, 455) > before, "read again once back");
  assert.equal(holdOf(row)?.disabled, true, "drawn from the new answer");
  await acts.refreshActs(ctx);
  assert.equal(holdOf(row)?.disabled, true);
});
