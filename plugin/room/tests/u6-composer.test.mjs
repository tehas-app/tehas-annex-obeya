// The box's own command /find, on a page with no search field: the words
// stay in the box and it says why, never dropped without a word. The
// window is the oracle's jsdom (npm ci --ignore-scripts in
// prototype/oracle). Under CI a missing jsdom fails this test; on a
// checkout of one's own it says so and stays aside.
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

test("/find with no search field on the page keeps the words in the box and says why", async (t) => {
  if (!windowOr(t)) return;
  const w = new JSDOM(
    `<!doctype html><html><head><base href="/app/"></head><body><div id="obeya-stream"></div><div id="obeya-thinking" hidden></div>
<form id="obeya-compose"><div id="obeya-ac" role="listbox" hidden></div><textarea id="obeya-box"></textarea></form></body></html>`,
    { url: "http://127.0.0.1:9/app/", pretendToBeVisual: true },
  ).window;
  for (const k of ["window", "document", "Node", "Element", "HTMLElement", "DocumentFragment", "Text", "Comment", "SVGElement", "MutationObserver", "Event", "MouseEvent"]) globalThis[k] = w[k] ?? w;
  const { mountComposer } = await import(new URL("../dist/view/composer.js", import.meta.url).href);
  const asked = [];
  const notes = [];
  const source = {
    request: async (method, path) => {
      asked.push(method + " " + path);
      return { ok: false, status: 404, body: null };
    },
    get: (path) => source.request("GET", path),
  };
  mountComposer({ document: w.document, store: { state: { login: "alice", phase: "ready", needs: [] }, actions: { patch() {} } }, source, toast: (x) => notes.push(x), confirm: async () => false });
  const box = w.document.getElementById("obeya-box");
  box.value = "/find dark mode";
  w.document.getElementById("obeya-compose").dispatchEvent(new w.Event("submit", { cancelable: true }));
  await new Promise((r) => setTimeout(r, 20));
  assert.equal(box.value, "/find dark mode", "the words stay in the box");
  assert.equal(notes.length, 1, "it says why");
  assert.deepEqual(asked, [], "nothing is sent");
});
