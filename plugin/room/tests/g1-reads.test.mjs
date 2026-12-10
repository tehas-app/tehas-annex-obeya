// What a press reads again: a write reads the ticket and the chat on screen
// again through their seams, each found by name and said by name when it
// is not there.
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

test("a press reads the ticket and the chat on screen again, each once", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const s = seams({ pinActions: () => {}, ticketChanged: () => {}, reloadChat: async () => {} });
  const { d, ctx } = await openPage(fixture((m, p) => (m === "POST" && p === "/t/431/act" ? ok({ said: "again" }) : null)), "t/431");
  acts.mountActs(ctx, s.find);
  const row = d.getElementById("obeya-presses");
  const again = await until(() => [...row.querySelectorAll("button")].find((b) => b.textContent === "Try again"));
  again.click();
  await until(() => s.calls.some(([n]) => n === "reloadChat") && s.calls.some(([n]) => n === "ticketChanged"));
  await settled();
  assert.deepEqual(s.calls.filter(([n]) => n === "ticketChanged"), [["ticketChanged", d]], "the ticket on screen is read again once");
  assert.deepEqual(s.calls.filter(([n]) => n === "reloadChat"), [["reloadChat"]], "and the chat once");
});

test("a release move reads the ticket and the chat on screen again, each once", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const s = seams({ pinActions: () => {}, ticketChanged: () => {}, reloadChat: () => {} });
  const { d, ctx } = await openPage(fixture((m, p) => (p === "/releases/move" ? ok({ ok: true, said: "#455 is in 0.9 now." }) : null)));
  acts.mountActs(ctx, s.find);
  const sel = await until(() => d.querySelector('#obeya-presses select[aria-label="Release of #455"]'));
  sel.value = "next";
  sel.dispatchEvent(new d.defaultView.Event("change", { bubbles: true }));
  await until(() => s.calls.length >= 2);
  await settled();
  assert.equal(s.calls.filter(([n]) => n === "ticketChanged").length, 1);
  assert.equal(s.calls.filter(([n]) => n === "reloadChat").length, 1);
});

test("a seam that is not there is said by its name, once, and stops nothing", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const find = acts.seamFinder({ pinActions: async () => ({}), ticketChanged: async () => ({}), reloadChat: async () => { throw new Error("would not load"); } });
  const said = await errors(async () => {
    const { d, ctx, toasts } = await openPage(fixture((m, p) => (m === "POST" && p === "/t/431/act" ? ok({ said: "again" }) : null)), "t/431");
    acts.mountActs(ctx, find);
    const row = d.getElementById("obeya-presses");
    const again = await until(() => [...row.querySelectorAll("button")].find((b) => b.textContent === "Try again"));
    again.click();
    again.click();
    await until(() => toasts.length || row.querySelector("button"));
    await settled();
    await settled();
  });
  for (const name of ["pinActions", "ticketChanged", "reloadChat"]) {
    assert.equal(said.filter((l) => l.startsWith(acts.seamAbsent(name))).length, 1, name + " is said once");
  }
  assert.equal(acts.seamAbsent("reloadChat"), "the actions row's seam reloadChat is not there");
});
