// The actions row's presses after they are made: every part hears a write
// even when one of them fails, Hold shows it is busy in the row as well,
// and Close leaves a view the person opened while it waited.
import test from "node:test";
import assert from "node:assert/strict";
import { JSDOM, NO_WINDOW, acts, openPage, fixture, ok, until, settled } from "./acts-page.mjs";

const loose = [];
process.on("unhandledRejection", (e) => loose.push(e));

test("a release move tells every part that hears writes, even past one that fails", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const heard = [];
  const off1 = acts.onActed(() => { throw new Error("a part that fails"); });
  const off2 = acts.onActed((n) => heard.push(n));
  const quiet = console.error;
  console.error = () => {};
  try {
    const { d, ctx, asked } = await openPage(fixture((m, p) => (p === "/releases/move" ? ok({ ok: true, said: "#455 is in 0.9 now." }) : null)));
    acts.mountActs(ctx);
    const sel = await until(() => d.querySelector('#obeya-presses select[aria-label="Release of #455"]'));
    sel.value = "next";
    sel.dispatchEvent(new d.defaultView.Event("change", { bubbles: true }));
    await until(() => asked.some(([, p]) => p === "/releases/move"));
    await until(() => heard.length);
    await settled();
    assert.deepEqual(heard, [455], "the part after the failing one hears the move");
    assert.deepEqual(loose, [], "and nothing is left unhandled");
  } finally {
    console.error = quiet;
    off1();
    off2();
  }
});

test("Hold in the row is busy while the hold its dialog asked for is on its way", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  let release;
  const held = new Promise((r) => (release = r));
  const { d, ctx } = await openPage(fixture((m, p) => (m === "POST" && p === "/t/455/act" ? held.then(() => ok({ said: "held" })) : null)));
  acts.mountActs(ctx);
  const row = d.getElementById("obeya-presses");
  const hold = () => [...row.querySelectorAll("button")].find((b) => b.textContent === "Hold");
  (await until(hold)).click();
  const dlg = d.getElementById("obeya-confirm");
  dlg.querySelector("input.obeya-hold-why").value = "Waits on design";
  dlg.querySelector("form").dispatchEvent(new d.defaultView.Event("submit", { cancelable: true }));
  assert.equal(await until(() => hold()?.getAttribute("aria-busy") === "true"), true, "the row's Hold is busy");
  assert.ok(hold().disabled);
  release();
  await until(() => !dlg.open);
  await until(() => hold() && hold().getAttribute("aria-busy") !== "true");
  assert.notEqual(hold().getAttribute("aria-busy"), "true", "and free once answered");
});

test("Close leaves the ticket view the person opened while it waited", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const { w, d, ctx } = await openPage(fixture(), "t/455?view=ticket");
  const row = acts.actsRow(ctx, 455);
  d.getElementById("obeya-sheet").append(row);
  const close = await until(() => [...row.querySelectorAll("button")].find((b) => b.textContent === "Close ticket"));
  close.click();
  const dlg = d.getElementById("obeya-closing");
  [...dlg.querySelectorAll("label.obeya-close-kind")].find((l) => l.textContent.trim() === "Done").querySelector("input").click();
  dlg.querySelector("form").dispatchEvent(new w.Event("submit", { cancelable: true }));
  // While the question waits the person goes to another ticket's view.
  w.history.pushState(null, "", "/app/t/431?view=ticket");
  d.getElementById("obeya-confirm").querySelector(".obeya-btn.obeya-danger").click();
  await until(() => !dlg.open);
  await settled();
  assert.equal(w.location.pathname + w.location.search, "/app/t/431?view=ticket");
});
