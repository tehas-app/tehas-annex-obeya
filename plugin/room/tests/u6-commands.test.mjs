// The Commands view in the sheet it shares with the ticket view and
// Milestones: it clears only what it drew, so a view drawn there before
// it is cleared is never wiped. The window is the oracle's jsdom (npm ci
// --ignore-scripts in prototype/oracle). Under CI a missing jsdom fails
// this test; on a checkout of one's own it says so and stays aside.
import { createRequire } from "node:module";
import test from "node:test";
import assert from "node:assert/strict";

const requireFromOracle = createRequire(new URL("../prototype/oracle/package.json", import.meta.url));
let JSDOM = null;
try {
  JSDOM = requireFromOracle("jsdom").JSDOM;
} catch {
  // Not installed: windowOr below says what that means here.
}

/** Whether the window is here to borrow; under CI it must be. @param {import("node:test").TestContext} t */
function windowOr(t) {
  if (JSDOM) return true;
  const why = "the oracle's jsdom is not installed here (npm ci --ignore-scripts in prototype/oracle)";
  if (process.env.CI) assert.fail(why + ", and under CI these tests must run");
  t.skip(why);
  return false;
}

test("the Commands view leaves the ticket view's drawing in the sheet when the address goes back to it", async (t) => {
  if (!windowOr(t)) return;
  const w = new JSDOM(`<!doctype html><html><head><base href="/app/"></head><body><dialog id="obeya-sheet"></dialog></body></html>`, { url: "http://127.0.0.1:9/app/t/431?view=ticket", pretendToBeVisual: true }).window;
  for (const k of ["window", "document", "Node", "Element", "HTMLElement", "DocumentFragment", "Text", "Comment", "SVGElement", "MutationObserver", "Event", "MouseEvent"]) globalThis[k] = w[k] ?? w;
  const route = await import(new URL("../dist/view/route.js", import.meta.url).href);
  const cmds = await import(new URL("../dist/view/commands.js", import.meta.url).href);
  const d = w.document;
  const sheet = d.getElementById("obeya-sheet");
  // A stand-in for the ticket view, followed first as app.ts mounts it: it
  // draws its own node while the address names it and clears only that.
  let mine = null;
  const ticket = (r) => {
    if (r.view === "ticket") {
      if (mine) return;
      mine = d.createElement("div");
      mine.className = "ticket-stand-in";
      sheet.append(mine);
      sheet.setAttribute("open", "");
      sheet.classList.add("obeya-wide");
    } else if (mine) {
      mine.remove();
      mine = null;
      sheet.classList.remove("obeya-wide");
      if (!sheet.children.length) sheet.removeAttribute("open");
    }
  };
  route.followRoute(w, ticket);
  ticket(route.routeFromLocation(w.location, route.baseOf(d)));
  cmds.mountCommands({ document: d, store: { state: {}, actions: { patch() {} } }, source: null, toast() {} });
  cmds.openCommands(d);
  assert.ok(sheet.querySelector("#obeya-sheet-title"), "the Commands view is drawn");
  assert.equal(sheet.querySelector(".ticket-stand-in"), null, "the ticket view cleared its own");
  w.history.back();
  for (let i = 0; i < 50 && w.location.search !== "?view=ticket"; i++) await new Promise((r) => setTimeout(r, 10));
  await new Promise((r) => setTimeout(r, 20));
  assert.equal(w.location.pathname + w.location.search, "/app/t/431?view=ticket");
  assert.ok(sheet.querySelector(".ticket-stand-in"), "the ticket view's drawing is still there");
  assert.equal(sheet.querySelector("#obeya-sheet-title"), null, "the Commands view took its own away");
  assert.ok(sheet.hasAttribute("open"), "and left the sheet open for it");
  assert.ok(sheet.classList.contains("obeya-wide"), "and its width too");
});
