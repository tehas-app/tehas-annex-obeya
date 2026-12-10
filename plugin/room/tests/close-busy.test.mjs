// The press that opened the Close dialog stays busy until the close is
// made and the row has read again: a ticket just closed offers no Close.
import test from "node:test";
import assert from "node:assert/strict";
import { JSDOM, NO_WINDOW, openPage, fixture, ok, until } from "./acts-page.mjs";

const close = JSDOM ? await import(new URL("../dist/view/close.js", import.meta.url).href) : {};

test("the Close press stays busy until the row has read the close", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const { w, d, ctx } = await openPage(fixture((m, p) => (m === "POST" ? ok({ said: "#455 is closed as done." }) : null)));
  const from = d.createElement("button");
  d.body.append(from);
  let readAgain;
  const reading = new Promise((r) => (readAgain = r));
  let closedCalled = false;
  close.askClose(ctx, 455, ["completed"], from, { tickets: () => [], said: () => "no", closed: () => ((closedCalled = true), reading) });
  const dlg = d.getElementById("obeya-closing");
  dlg.querySelector("input[type=radio]").click();
  dlg.querySelector("form").dispatchEvent(new w.Event("submit", { cancelable: true }));
  d.getElementById("obeya-confirm").querySelector(".obeya-btn.obeya-danger").click();
  await until(() => closedCalled);
  assert.ok(from.disabled && from.getAttribute("aria-busy") === "true", "still busy while the row reads again");
  readAgain();
  await until(() => !from.disabled);
  assert.equal(from.disabled, false, "free once read");
});
