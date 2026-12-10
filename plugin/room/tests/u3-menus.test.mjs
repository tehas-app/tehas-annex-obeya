// The tour's menu hook (U3): a menu that opened saying it was not there
// draws once its part says how, the missing line names the menu as its
// button does, and a name that is no menu opens nothing. The window is the
// oracle's jsdom, as in view.test.mjs; where the oracle has not been
// installed these tests say so and stay aside.
import { createRequire } from "node:module";
import test from "node:test";
import assert from "node:assert/strict";

const requireFromOracle = createRequire(new URL("../prototype/oracle/package.json", import.meta.url));
let JSDOM = null;
try {
  JSDOM = requireFromOracle("jsdom").JSDOM;
} catch {
  // The pages step installs the oracle; a room run on a bare checkout has no window to borrow.
}
const NO_WINDOW = "the oracle's jsdom is not installed here (npm ci in the oracle folder)";

const PAGE = `<!doctype html><html><head><base href="/app/"></head><body>
<header><nav>
<button id="obeya-tasks-btn" aria-expanded="false"></button><button id="obeya-milestones" aria-expanded="false"></button><button id="obeya-pins-btn" aria-expanded="false"></button>
</nav><div class="obeya-search" id="obeya-search"><input id="obeya-q"><div id="obeya-results" hidden></div></div></header>
<div id="obeya-dock" hidden></div><div id="obeya-scrim" hidden></div><div id="obeya-mega" hidden></div>
<div id="obeya-attn"></div><span id="obeya-attn-n"></span><div id="obeya-chats"></div><div id="obeya-epics"></div>
<p id="obeya-out">outside</p>
<dialog id="obeya-list"><h2 id="obeya-list-title"></h2><input id="obeya-list-filter"><button id="obeya-list-close"></button><div id="obeya-list-body"></div></dialog>
</body></html>`;

const TICKETS = [{ n: 421, title: "Dark mode for the dashboard", stage: "queue", kind: "queued", epic: null, release: "next" }];
const CHAT = { cid: "dk4", title: "Dark mode for the dashboard", kind: "epic", ticket: 421, pinned: false, at: Date.now() };

/** A source as the annex's sample: the search finds one message in each chat `w.chats` holds now; `w.reads` counts the /state reads. */
function source(w) {
  const answer = (path) => {
    if (path === "/state") {
      w.reads = (w.reads ?? 0) + 1;
      return { ok: true, status: 200, body: { login: "ana", readable: true, chats: w.chats, pins: [], anchors: { tasks: false, milestones: false }, recent: [] } };
    }
    if (path === "/tickets") return { ok: true, status: 200, body: { tickets: TICKETS, left_out: [], places_unread: false } };
    if (path === "/releases") return { ok: true, status: 200, body: { slots: [] } };
    if (path.startsWith("/search")) {
      const messages = w.chats.map((c) => ({ cid: c.cid, seq: 2, title: c.title, who: "@ana", snippet: "Is dark mode ready?", at: Date.now(), related: false }));
      return { ok: true, status: 200, body: { tickets: [], messages, places_unread: false } };
    }
    return { ok: false, status: 404, body: null };
  };
  return { get: async (path) => answer(path), request: async (_m, path) => answer(path) };
}

let opened = 0;
async function openRoom(at, w) {
  const dom = new JSDOM(PAGE, { url: "http://127.0.0.1:9/app" + at, pretendToBeVisual: true });
  const win = dom.window;
  for (const k of ["window", "document", "Node", "Element", "HTMLElement", "DocumentFragment", "Text", "Comment", "SVGElement", "MutationObserver", "Event", "MouseEvent"]) {
    globalThis[k] = win[k] ?? win;
  }
  const dlg = win.document.getElementById("obeya-list");
  dlg.showModal = () => dlg.setAttribute("open", "");
  dlg.close = () => { if (dlg.hasAttribute("open")) { dlg.removeAttribute("open"); dlg.dispatchEvent(new win.Event("close")); } };
  const part = (name) => import(new URL("../dist/view/" + name + ".js", import.meta.url).href + "?m" + ++opened);
  const side = await import(new URL("../dist/view/side.js", import.meta.url).href);
  side.forgetWorld();
  const ctx = { document: win.document, store: { state: { phase: "ready", needs: [], login: "ana" } }, source: source(w), toast() {}, confirm: async () => true };
  return { w: win, d: win.document, ctx, side, part };
}

const until = async (fn, ms = 2000) => {
  const end = Date.now() + ms;
  for (;;) {
    const v = fn();
    if (v || Date.now() > end) return v;
    await new Promise((r) => setTimeout(r, 10));
  }
};
const settle = () => new Promise((r) => setTimeout(r, 350));

test("a menu that opened saying it was not there draws once its part says how", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const { d, part } = await openRoom("/", { chats: [CHAT] });
  const mega = await part("mega");
  const box = d.getElementById("obeya-mega");
  mega.showMega("milestones");
  assert.ok(box.querySelector(".obeya-empty"), "it says the menu is not there");
  mega.megaDrawer("milestones", (b) => { b.append(d.createElement("i")); });
  mega.showMega("milestones");
  assert.equal(box.hidden, false);
  assert.equal(box.querySelector(".obeya-empty"), null, "the line is gone");
  assert.ok(box.querySelector("i"), "the part's drawing shows");
  mega.showMega(null);
});

test("the pinned chats menu, missing, says so in the name its button wears", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const { d, part } = await openRoom("/", { chats: [CHAT] });
  const mega = await part("mega");
  mega.showMega("pins");
  assert.equal(d.querySelector("#obeya-mega .obeya-empty")?.textContent, "The Pinned chats menu is not there.");
  mega.showMega(null);
});

test("the menu hook ignores a name that is no menu", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const { d, part } = await openRoom("/", { chats: [CHAT] });
  const mega = await part("mega");
  const box = d.getElementById("obeya-mega");
  for (const name of ["toString", "bogus", "__proto__"]) {
    mega.showMega(name);
    assert.equal(box.hidden, true, name + " opens nothing");
    assert.equal(mega.megaOpen(), null);
  }
});
