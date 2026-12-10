// A ticket view's row is read again on its way into the page unless it was
// in the page already: a row placed twice, or carried in by a container
// that also moves, in the task it arrives, still counts as arriving.
import test from "node:test";
import assert from "node:assert/strict";
import { JSDOM, NO_WINDOW, acts, openPage, fixture, settled, until, ok, VIEWS, CLOSE } from "./acts-page.mjs";

const HELD = { stage: "queue", actions: [{ kind: "top", text: "Move to the front", enabled: true }, { kind: "hold", text: "Hold", enabled: false, why: "It is on hold." }, CLOSE()] };
const holdOf = (row) => [...row.querySelectorAll("button")].find((b) => b.textContent === "Hold");
const reads = (asked) => asked.filter(([, p]) => p === "/t/455/view").length;

/** A page whose ticket view answer can change, and a row read before it is put in. */
async function readFirst() {
  let view = VIEWS[455];
  const page = await openPage(fixture((m, p) => (p === "/t/455/view" ? ok(view) : null)));
  const sheet = page.d.getElementById("obeya-sheet");
  const row = acts.actsRow(page.ctx, 455);
  await settled();
  view = HELD;
  return { ...page, sheet, row, held: () => (view = HELD) };
}

test("a row read first, put in and placed again in one task, is read again", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const { d, sheet, row, asked } = await readFirst();
  const pin = sheet.appendChild(d.createElement("div"));
  await settled();
  const before = reads(asked);
  sheet.append(row);
  pin.append(row);
  assert.equal(await until(() => holdOf(row)?.disabled, 1000), true, "a held ticket still offers Hold");
  assert.ok(reads(asked) > before, "no read on its way in");
});

test("a row read first, carried in by a container taken out and put back in one task, is read again", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const { d, sheet, row } = await readFirst();
  const pin = sheet.appendChild(d.createElement("div"));
  await settled();
  pin.remove();
  pin.append(row);
  sheet.append(pin);
  assert.equal(await until(() => holdOf(row)?.disabled, 1000), true, "a held ticket still offers Hold");
});

test("a row read first, put in a held container that moves in the same task, is read again", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const { d, sheet, row, asked } = await readFirst();
  const c = sheet.appendChild(d.createElement("div"));
  await settled();
  const before = reads(asked);
  c.append(row);
  const y = sheet.appendChild(d.createElement("div"));
  y.append(c);
  assert.equal(await until(() => holdOf(row)?.disabled, 1000), true, "a held ticket still offers Hold");
  assert.ok(reads(asked) > before, "no read on its way in");
});

test("a row out of the page in a container that comes back and moves in one task is read again", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  let view = VIEWS[455];
  const { d, ctx } = await openPage(fixture((m, p) => (p === "/t/455/view" ? ok(view) : null)));
  const sheet = d.getElementById("obeya-sheet");
  const x = sheet.appendChild(d.createElement("div"));
  const row = acts.actsRow(ctx, 455);
  x.append(row);
  await acts.refreshActs(ctx);
  await settled();
  x.remove();
  await settled();
  view = HELD;
  const y = sheet.appendChild(d.createElement("div"));
  await settled();
  sheet.append(x);
  y.append(x);
  assert.equal(await until(() => holdOf(row)?.disabled, 1000), true, "a held ticket still offers Hold");
});

test("a row moved through a new container in one task is not read again", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const { d, ctx, asked } = await openPage(fixture());
  const sheet = d.getElementById("obeya-sheet");
  const p = sheet.appendChild(d.createElement("div"));
  const row = acts.actsRow(ctx, 455);
  p.append(row);
  await acts.refreshActs(ctx);
  await settled();
  const before = asked.length;
  p.remove();
  const q = d.createElement("div");
  q.append(row);
  sheet.append(q);
  await settled();
  await settled();
  assert.equal(asked.length - before, 0, "reads for one move");
  assert.equal(row.hidden, false);
  assert.ok(holdOf(row));
});
