// The page's own question, as the built page draws it: the two presses of
// the confirm must be heard. The vendored Solid on the built page never
// delegates an onClick drawn through the html template, so a press made
// that way is not heard and the question never settles; every caller of
// ctx.confirm then does nothing. The person's own way to the question is
// the account menu's history clear: it asks through ctx.confirm and
// clears only when the answer is yes. The room is booted whole, as
// u8-store.test.mjs boots it, so the question is the page's real one.
import test from "node:test";
import assert from "node:assert/strict";
import { openPage, windowOr } from "./u8-page.mjs";

const dist = (name) => import(new URL("../dist/view/" + name + ".js", import.meta.url).href);

const STATE = { login: "ana", factory: "acme-web", toured: true, chats: [{ draft: "open" }], pins: [], recent: [], needs: [] };
const CLEAR = (sent) => sent.some(([m, path]) => m === "POST" && path === "/history/clear");

/** The room booted on a fake host port, with every ask the room made. */
async function room(t) {
  const p = await openPage({});
  const w = p.w;
  const sent = [];
  // The host's wire: its context first, then each call answered by id,
  // the path under the factory's scope the context named.
  const port = {
    onmessage: null,
    postMessage(m) {
      const path = (m.path ?? "").replace(/^f\/acme-web\//, "/");
      sent.push([m.method ?? m.type, path]);
      const body = path === "/state" ? STATE
        : path === "/tickets" ? { tickets: [] }
        : path === "/history/clear" ? { removed: { chats: 1 } }
        : null;
      const status = body === null ? 404 : 200;
      setTimeout(() => port.onmessage?.({ data: { type: "response", v: 1, id: m.id, status, body: body ?? { error: "This is not here." } } }), 1);
    },
  };
  setTimeout(() => port.onmessage?.({ data: { type: "context", v: 1, part: "acme-web", view: "room", theme: null, locale: null, protocol: 1, framed: null } }), 1);
  w.document.body.setAttribute("aria-busy", "true");
  const quiet = console.error;
  console.error = () => {};
  t.after(() => {
    console.error = quiet;
  });
  const { boot } = await dist("app");
  boot(w, w.document, port);
  for (let i = 0; i < 400 && w.document.body.hasAttribute("aria-busy"); i++) await p.settled(10);
  assert.ok(!w.document.body.hasAttribute("aria-busy"), "the room started");
  return { ...p, sent };
}

const until = async (fn, ms = 2000) => {
  for (let t = 0; t < ms; t += 10) {
    const v = fn();
    if (v) return v;
    await new Promise((r) => setTimeout(r, 10));
  }
  return fn();
};

/**
 * Opens the account menu and presses Clear my history, so the page's own
 * question stands open. Hands back the page and the question's presses.
 * @param {import("node:test").TestContext} t
 */
async function questioned(t) {
  const p = await room(t);
  p.$("#obeya-user").click();
  await p.settled(30);
  p.byText(".obeya-up-item", "Clear my history").click();
  const dlg = p.$("#obeya-confirm");
  const title = await until(() => (dlg.open ? dlg.querySelector("h2#obeya-confirm-title") : null));
  assert.ok(title, "the question opens in the page's dialog");
  assert.equal(title.textContent, "Clear all your history?");
  const foot = dlg.querySelector(".obeya-confirm-foot");
  assert.ok(foot, "the question has its foot of presses");
  const presses = [...foot.querySelectorAll(".obeya-btn")];
  const yes = presses.find((b) => b.textContent === "Clear all my history");
  const no = presses.find((b) => b.textContent === "Keep my history");
  assert.ok(yes, "the yes press is drawn");
  assert.ok(no, "the no press is drawn");
  return { p, dlg, yes, no };
}

test("pressing the yes press settles the question true and the clearing runs", async (t) => {
  if (!windowOr(t)) return;
  const { p, dlg, yes } = await questioned(t);
  yes.click();
  await until(() => CLEAR(p.sent));
  assert.ok(CLEAR(p.sent), "the yes press is heard, the question settles true, and the clearing runs");
  assert.equal(dlg.open, false, "the dialog closes");
});

test("pressing the no press settles the question false and nothing runs", async (t) => {
  if (!windowOr(t)) return;
  const { p, dlg, no } = await questioned(t);
  no.click();
  await until(() => !dlg.open);
  assert.equal(dlg.open, false, "the no press is heard and the question closes");
  await p.settled(60);
  assert.ok(!CLEAR(p.sent), "a kept history asks nothing of the annex");
});

test("closing the question settles it false and nothing runs", async (t) => {
  if (!windowOr(t)) return;
  const { p, dlg } = await questioned(t);
  dlg.close();
  assert.equal(dlg.open, false, "the dialog closes");
  await p.settled(60);
  assert.ok(!CLEAR(p.sent), "a closed question clears nothing");
});
