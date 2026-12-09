// The view under a browser's own window: the side's needs rows and the
// chat's hello, mounted together on a page with a base, as the fixture
// serves it. A press of a row must leave the address naming the view on
// screen (the promise the route keeps), so the hello of the new chat is
// gone when the address names a ticket, and back brings it again. The
// window is the oracle's jsdom, installed with the oracle (npm ci in
// prototype/oracle): CI's room job installs it before npm test, as the
// gate's pages step does. Under CI (CI set) a missing jsdom fails these
// two tests, so they can never pass there unrun; on a checkout of one's
// own without the oracle they say so and stay aside.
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

/**
 * Whether the window is here to borrow. Without it the test fails under
 * CI, where the oracle is always installed first, and stays aside on a
 * checkout of one's own. @param {import("node:test").TestContext} t
 */
function windowOr(t) {
  if (JSDOM) return true;
  const why = "the oracle's jsdom is not installed here (npm ci --ignore-scripts in prototype/oracle)";
  if (process.env.CI) assert.fail(why + ", and under CI these tests must run");
  t.skip(why);
  return false;
}

const PAGE = `<!doctype html><html><head><base href="/app/"></head><body>
<div id="obeya-attn"></div><span id="obeya-attn-n"></span><div id="obeya-stream"></div></body></html>`;

/** Opens the page the way the fixture serves it, under its base. */
async function openRoom() {
  const dom = new JSDOM(PAGE, { url: "http://127.0.0.1:9/app/", pretendToBeVisual: true });
  const w = dom.window;
  for (const k of ["window", "document", "Node", "Element", "HTMLElement", "DocumentFragment", "Text", "Comment", "SVGElement", "MutationObserver", "Event", "MouseEvent"]) {
    globalThis[k] = w[k] ?? w;
  }
  globalThis.window = w;
  globalThis.document = w.document;
  const { mountSide } = await import(new URL("../dist/view/side.js", import.meta.url).href);
  const { mountChat } = await import(new URL("../dist/view/chat.js", import.meta.url).href);
  const state = {
    login: "ana",
    phase: "ready",
    needs: [
      { kind: "review", n: 431, text: "Checkout fails" },
      { kind: "left", cid: "wk7", text: "A decision is waiting" },
    ],
  };
  const ctx = { document: w.document, store: { state } };
  mountSide(ctx);
  mountChat(ctx);
  // The built driver's own way of reading the address back, under the base.
  const route = () => {
    const l = w.location;
    const at = l.pathname.startsWith("/app") ? l.pathname.slice(4) : l.pathname;
    return (at || "/") + l.search + l.hash;
  };
  const hello = () => !!w.document.querySelector("#obeya-stream .obeya-hello");
  const row = (part) => [...w.document.querySelectorAll("#obeya-attn .obeya-row")].find((b) => b.textContent.includes(part));
  const settled = () => new Promise((r) => setTimeout(r, 50));
  return { w, route, hello, row, settled };
}

test("a press of a needs row answers with the address of the chat it names", async (t) => {
  if (!windowOr(t)) return;
  const { route, row, settled } = await openRoom();
  assert.equal(route(), "/", "the page sits at its entry address");
  row("#431").click(); // the browser's own click, as a press is
  await settled();
  assert.equal(route(), "/t/431", "the row's press wrote its ticket's address (the listener is the browser's own)");
  row("decision").click();
  await settled();
  assert.equal(route(), "/c/wk7", "a row of a chat writes that chat's address");
});

test("the page hears its own write: the press hides the hello, back brings it", async (t) => {
  if (!windowOr(t)) return;
  const { w, route, hello, row, settled } = await openRoom();
  assert.equal(hello(), true, "the new chat greets the person at the entry address");
  row("#431").click();
  await settled();
  assert.equal(route(), "/t/431", "the press wrote the ticket's address");
  assert.equal(hello(), false, "the address names the ticket on screen, so the hello of the new chat is gone");
  w.history.back();
  await settled();
  assert.equal(route(), "/", "back returns to the entry address");
  assert.equal(hello(), true, "and the hello of the new chat is drawn again");
  w.history.forward();
  await settled();
  assert.equal(route(), "/t/431", "forward returns to the ticket's address");
  assert.equal(hello(), false, "and the hello is gone again, as it was by the press");
});
