// The actions row keeps the newest answer of each kind, whatever order the
// answers land in, and lets go of a ticket view's row that left the page,
// even one that left before its first answer.
import test from "node:test";
import assert from "node:assert/strict";
import { JSDOM, NO_WINDOW, acts, VIEWS, CLOSE, openPage, fixture, ok, until, settled, shown } from "./acts-page.mjs";

const FREE = VIEWS[455];
const HELD = { stage: "queue", actions: [{ kind: "top", text: "Move to the front", enabled: true }, { kind: "hold", text: "Hold", enabled: false, why: "#455 is on hold." }, CLOSE()] };
const holdOf = (row) => [...row.querySelectorAll("button")].find((b) => b.textContent === "Hold");

test("an older answer that lands last does not undo a newer one", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  let releaseOld;
  const oldGate = new Promise((r) => (releaseOld = r));
  let views = 0, tickets = 0;
  const { d, ctx } = await openPage(fixture((m, p) => {
    if (p === "/t/455/view") return ++views === 1 ? oldGate.then(() => ok(FREE)) : ok(HELD);
    // The first tickets' answer is old too: 455 still in the backlog.
    if (p === "/tickets") return ++tickets === 1 ? oldGate.then(() => ok({ tickets: [] })) : null;
    return null;
  }));
  const row = acts.actsRow(ctx, 455);
  d.getElementById("obeya-sheet").append(row);
  await acts.refreshActs(ctx);
  assert.equal(holdOf(row)?.disabled, true, "the newer answer: on hold");
  releaseOld();
  await settled();
  await settled();
  assert.equal(holdOf(row)?.disabled, true, "still on hold once the older answer lands");
  assert.ok(shown(row).includes("Prioritize"), "and the newer tickets stand: " + shown(row));
});

test("a ticket view's row that leaves the page before its first answer is read no more", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  let gate;
  const g = new Promise((r) => (gate = r));
  const { d, ctx, asked } = await openPage(fixture((m, p) => (p === "/t/431/view" ? g.then(() => ok(VIEWS[431])) : null)));
  const row = acts.actsRow(ctx, 431);
  d.getElementById("obeya-sheet").append(row);
  row.remove();
  gate();
  await settled();
  for (let i = 0; i < 5; i++) await acts.refreshActs(ctx);
  assert.equal(asked.filter(([, p]) => p === "/t/431/view").length, 1);
});

test("a ticket view's row put in the page after its first answer is still drawn and read again", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const { d, ctx, asked } = await openPage(fixture());
  const row = acts.actsRow(ctx, 431);
  await acts.refreshActs(ctx);
  await settled();
  d.getElementById("obeya-sheet").append(row);
  await until(() => !row.hidden);
  assert.ok(shown(row).includes("Try again"), shown(row).join("|"));
  const before = asked.filter(([, p]) => p === "/t/431/view").length;
  await acts.refreshActs(ctx);
  assert.equal(asked.filter(([, p]) => p === "/t/431/view").length, before + 1, "read again with the others");
  row.remove();
  await acts.refreshActs(ctx);
  assert.equal(asked.filter(([, p]) => p === "/t/431/view").length, before + 1, "and let go once it leaves");
});
