// The side's lists, the search, the menus and the dock (U3) where a read
// is slow, an answer is odd or a part lands later: the search shows its
// hits once its own answer is in, a pane that waits says so with a
// placeholder, a stage the annex knows opens its list, a removed chat
// leaves the hits, and the dock never opens an empty menu. The window is
// the oracle's jsdom, as in view.test.mjs; where the oracle has not been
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
<dialog id="obeya-list"><h2 id="obeya-list-title"></h2><input id="obeya-list-filter"><button id="obeya-list-close"></button><div id="obeya-list-body"></div></dialog>
</body></html>`;

const TICKETS = [
  { n: 421, title: "Dark mode for the dashboard", stage: "queue", kind: "queued", epic: null, release: "next" },
  { n: 440, title: "Footer overlaps the chat on phones", stage: "build", kind: "underway", epic: null, release: "current" },
];
const CHAT = { cid: "dk4", title: "Dark mode for the dashboard", kind: "epic", ticket: 421, pinned: false, at: Date.now() };

/**
 * A source that answers as the annex's sample does. `w.wait` holds how
 * long a path waits before it answers; `w.tickets`, `w.chats` and
 * `w.anchors` replace the sample's.
 */
function source(w = {}) {
  const answer = (path) => {
    if (path === "/state") return { ok: true, status: 200, body: { login: "ana", readable: true, chats: w.chats ?? [CHAT], pins: [], anchors: w.anchors ?? { tasks: false, milestones: false }, recent: [{ n: 421, at: Date.now() }] } };
    if (path === "/tickets") return { ok: true, status: 200, body: { tickets: w.tickets ?? TICKETS, left_out: [], places_unread: false } };
    if (path === "/releases") return { ok: true, status: 200, body: { slots: [{ slot: "current", title: "0.8 Hiljainen Hirvi", units: [] }, { slot: "next", title: "0.9 Ripeä Ilves", units: [] }] } };
    if (path.startsWith("/search")) return { ok: true, status: 200, body: { tickets: [{ n: 421, title: "Dark mode for the dashboard", stage: "queue", release: "next", related: false, pull: null }], messages: [{ cid: "dk4", seq: 2, title: "Dark mode for the dashboard", who: "@ana", snippet: "Is dark mode ready?", at: Date.now(), related: false }], places_unread: false } };
    if (path.startsWith("/chats/")) return { ok: true, status: 200, body: {} };
    return { ok: false, status: 404, body: null };
  };
  const later = async (path) => {
    const key = Object.keys(w.wait ?? {}).find((k) => path.startsWith(k));
    if (key) await new Promise((r) => setTimeout(r, w.wait[key]));
    return answer(path);
  };
  return { get: later, request: async (_m, path) => later(path) };
}

let opened = 0;
/** Opens the page at `at` under its base, with the world forgotten and each part loaded afresh. */
async function openRoom(at, w = {}) {
  const dom = new JSDOM(PAGE, { url: "http://127.0.0.1:9/app" + at, pretendToBeVisual: true });
  const win = dom.window;
  for (const k of ["window", "document", "Node", "Element", "HTMLElement", "DocumentFragment", "Text", "Comment", "SVGElement", "MutationObserver", "Event", "MouseEvent"]) {
    globalThis[k] = win[k] ?? win;
  }
  const dlg = win.document.getElementById("obeya-list");
  dlg.showModal = () => dlg.setAttribute("open", "");
  dlg.close = () => { if (dlg.hasAttribute("open")) { dlg.removeAttribute("open"); dlg.dispatchEvent(new win.Event("close")); } };
  const part = (name) => import(new URL("../dist/view/" + name + ".js", import.meta.url).href + "?f" + ++opened);
  const side = await import(new URL("../dist/view/side.js", import.meta.url).href);
  side.forgetWorld();
  const ctx = { document: win.document, store: { state: { phase: "ready", needs: [], login: "ana" } }, source: source(w), toast() {}, confirm: async () => true };
  return { w: win, d: win.document, ctx, side, part };
}

const until = async (fn, ms = 2000) => {
  const end = Date.now() + ms;
  for (;;) {
    const v = fn();
    if (v) return v;
    if (Date.now() > end) return v;
    await new Promise((r) => setTimeout(r, 10));
  }
};
/** The hits that name a chat, not a ticket. */
const chatHits = (res) => [...res.querySelectorAll(".obeya-hit")].filter((h) => !h.querySelector(".obeya-num")).length;
const pause = (ms) => new Promise((r) => setTimeout(r, ms));

test("the search shows its hits once its own answer is in, while the releases are still out", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const { w, d, ctx, part } = await openRoom("/", { wait: { "/releases": 2500 } });
  (await part("search")).mountSearch(ctx);
  const q = d.getElementById("obeya-q"), res = d.getElementById("obeya-results");
  q.value = "dark";
  q.dispatchEvent(new w.Event("input"));
  await until(() => res.querySelector(".obeya-hit"), 1200);
  assert.equal(res.querySelector(".obeya-searching"), null, "no Searching once the search has answered");
  assert.ok(res.querySelector(".obeya-hit"), "the hits show before the releases are read");
  // The release names come in when the releases do.
  assert.ok(await until(() => [...res.querySelectorAll(".obeya-where")].some((x) => x.textContent.startsWith("0.9 Ripeä Ilves · ")), 3000));
});

test("the Idea column's View all opens the Idea list", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const ideas = [1, 2, 3, 4].map((i) => ({ n: 500 + i, title: "Idea " + i, stage: "idea", kind: "idea", epic: null, release: null }));
  const { w, d, ctx, part } = await openRoom("/", { tickets: TICKETS.concat(ideas) });
  (await part("list")).mountList(ctx);
  (await part("mega")).mountMega(ctx);
  d.getElementById("obeya-tasks-btn").click();
  const all = await until(() => d.querySelector("#obeya-mega .obeya-s-idea .obeya-col-all"));
  assert.equal(all?.textContent, "View all 4");
  all.click();
  await until(() => d.getElementById("obeya-list").hasAttribute("open"), 500);
  assert.equal(w.location.search, "?list=stage&stage=idea&sort=n&dir=asc", "the list names the order it shows");
  assert.equal(d.getElementById("obeya-list").hasAttribute("open"), true, "the Idea list opens");
});

test("the tickets pane shows a placeholder while the tickets are out", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const { d, ctx, side } = await openRoom("/", { wait: { "/tickets": 800 } });
  side.mountSide(ctx);
  await pause(200);
  assert.ok(d.querySelector("#obeya-epics .obeya-skel-wrap"), "a placeholder while the read is out");
  assert.ok(await until(() => d.querySelector("#obeya-epics .obeya-row")), "the rows once it is in");
  assert.equal(d.querySelector("#obeya-epics .obeya-skel-wrap"), null);
});

test("a mark falls on the word even where lowercasing makes a letter longer", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const { part } = await openRoom("/");
  const { mark } = await part("list");
  assert.deepEqual(mark("İİİİ dark mode", "dark"), ["İİİİ ", "dark", " mode"]);
  assert.deepEqual(mark("Is DARK mode ready?", "dark"), ["Is ", "DARK", " mode ready?"]);
  assert.deepEqual(mark("nothing here", "dark"), ["nothing here", "", ""]);
});

test("a malformed chat in the state is left out, and the others still show", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const { d, ctx, side } = await openRoom("/", { chats: [null, 7, { title: "no id" }, CHAT] });
  side.mountSide(ctx);
  assert.ok(await until(() => d.querySelector("#obeya-chats .obeya-row")), "the good chat shows");
  assert.equal(d.querySelectorAll("#obeya-chats .obeya-row").length, 1);
  assert.equal(d.querySelector("#obeya-chats .obeya-skel-wrap"), null, "no placeholder left waiting");
});

test("a chat removed from the side leaves the search's hits", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const { w, d, ctx, side, part } = await openRoom("/");
  side.mountSide(ctx);
  (await part("search")).mountSearch(ctx);
  await until(() => d.querySelector("#obeya-chats .obeya-row"));
  const q = d.getElementById("obeya-q"), res = d.getElementById("obeya-results");
  q.value = "dark";
  q.dispatchEvent(new w.Event("input"));
  await until(() => res.querySelector(".obeya-hit"));
  assert.equal(chatHits(res), 1, "the chat's hit shows");
  d.querySelector("#obeya-chats .obeya-row .obeya-x").click();
  await until(() => !d.querySelector("#obeya-chats .obeya-row"));
  await pause(50);
  assert.equal(chatHits(res), 0, "its hit is gone too");
  assert.equal(res.querySelectorAll(".obeya-hit .obeya-num").length, 1, "the ticket's hit stays");
});

test("the dock's Milestones asks the top bar's button while no Milestones menu is known", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const { d, ctx, part } = await openRoom("/", { anchors: { tasks: false, milestones: true } });
  (await part("mega")).mountMega(ctx);
  let asked = 0;
  d.getElementById("obeya-milestones").addEventListener("click", () => asked++);
  const name = await until(() => d.querySelector("#obeya-dock .obeya-dock-name"));
  name.click();
  assert.equal(asked, 1, "the press went to the Milestones button");
  assert.equal(d.getElementById("obeya-mega").hidden, true, "no empty menu");
});

test("the dock's stages show a placeholder while the tickets are out, never counts of nothing", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const { d, ctx, part } = await openRoom("/", { anchors: { tasks: true, milestones: false }, wait: { "/tickets": 800 } });
  (await part("mega")).mountMega(ctx);
  await until(() => !d.getElementById("obeya-dock").hidden);
  await pause(100);
  assert.equal(d.querySelectorAll("#obeya-dock .obeya-stage").length, 0, "no stage counted before the tickets are read");
  assert.ok(d.querySelector("#obeya-dock .obeya-skel-wrap"), "a placeholder in their place");
  assert.ok(await until(() => d.querySelector("#obeya-dock .obeya-stage")), "the stages once the tickets are in");
  assert.equal(d.querySelector("#obeya-dock .obeya-skel-wrap"), null);
});
