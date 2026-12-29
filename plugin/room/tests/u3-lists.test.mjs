// The side's lists, the search and the menus (U3) under a browser's own
// window: the lists dialog follows the address and says what cannot be
// read in place of its rows, the search asks the annex and says a search
// that cannot be read so, and the menu region has one host that opens
// and closes each top bar menu. The source is a stand-in that answers as
// the annex's sample does. The window is the oracle's jsdom, as in
// view.test.mjs; where the oracle has not been installed these tests say
// so and stay aside.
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
  { n: 457, title: "Faster first load of the console", stage: null, kind: "tehas:p-audit-review", epic: null, release: "backlog" },
];

/** A source that answers as the annex's sample does; `world` names what fails. */
function source(world = {}) {
  const asked = [];
  const answer = (path) => {
    if (path === "/state") return { ok: true, status: 200, body: { login: "ana", readable: true, chats: [{ cid: "dk4", title: "Dark mode for the dashboard", kind: "epic", ticket: 421, pinned: true, at: Date.now() }], pins: ["dk4"], anchors: { tasks: false, milestones: false }, recent: [] } };
    if (path === "/tickets") return { ok: true, status: 200, body: { tickets: TICKETS, left_out: world.leftOut ?? [], places_unread: !!world.releasesUnread } };
    if (path === "/releases") return world.releasesUnread ? { ok: false, status: 502, body: { error: "Obeya cannot reach the factory's records just now." } } : { ok: true, status: 200, body: { slots: [{ slot: "current", title: "0.8 Hiljainen Hirvi", units: [] }, { slot: "next", title: "0.9 Ripeä Ilves", units: [] }] } };
    if (path.startsWith("/search")) {
      if (world.searchUnread) return { ok: false, status: 503, body: { error: "Search cannot be read just now." } };
      return { ok: true, status: 200, body: { tickets: [{ n: 421, title: "Dark mode for the dashboard", stage: "queue", release: "next", related: false, pull: null }], messages: [{ cid: "dk4", seq: 2, title: "Dark mode for the dashboard", who: "@ana", snippet: "Is dark mode ready?", at: Date.now(), related: false }], places_unread: !!world.releasesUnread } };
    }
    return { ok: false, status: 404, body: null };
  };
  return { asked, get: async (path) => (asked.push(path), answer(path)), request: async (_m, path) => (asked.push(path), answer(path)) };
}

/** Opens the page at `at` under its base, or in the hash of a page with none, with the world forgotten. */
async function openRoom(at, world, page = PAGE) {
  const dom = new JSDOM(page, { url: "http://127.0.0.1:9/app" + (page === PAGE ? "" : "/#") + at, pretendToBeVisual: true });
  const w = dom.window;
  for (const k of ["window", "document", "Node", "Element", "HTMLElement", "DocumentFragment", "Text", "Comment", "SVGElement", "MutationObserver", "Event", "MouseEvent"]) {
    globalThis[k] = w[k] ?? w;
  }
  const dlg = w.document.getElementById("obeya-list");
  // jsdom has no modal dialogs: open and close are the attribute, as a browser's.
  dlg.showModal = () => dlg.setAttribute("open", "");
  dlg.close = () => { if (dlg.hasAttribute("open")) { dlg.removeAttribute("open"); dlg.dispatchEvent(new w.Event("close")); } };
  const side = await import(new URL("../dist/view/side.js", import.meta.url).href);
  side.forgetWorld();
  const ctx = { document: w.document, store: { state: { phase: "ready", needs: [], login: "ana" } }, source: source(world), toast() {}, confirm: async () => false };
  return { w, d: w.document, ctx, side };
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

test("a list of tickets whose releases cannot be read says so over its rows, each release unreadable", async (t) => {
  if (!JSDOM) return t.skip("the oracle's jsdom is not installed here (npm ci in the oracle folder)");
  const { d, ctx, side } = await openRoom("/?list=tasks", { releasesUnread: true });
  void side;
  const { mountList } = await import(new URL("../dist/view/list.js", import.meta.url).href);
  mountList(ctx);
  const rows = await until(() => d.querySelectorAll("#obeya-list-body tbody tr").length);
  assert.ok(rows > 0, "the list shows its tickets");
  assert.equal(d.getElementById("obeya-list").hasAttribute("open"), true, "the address opened the dialog");
  const line = d.querySelector("#obeya-list-body p.obeya-no-comments");
  assert.equal(line?.textContent, "The releases cannot be read now.");
  assert.equal(line?.nextElementSibling?.tagName, "TABLE", "the line stands right over the table");
  const at = [...d.querySelectorAll("#obeya-list-body thead th")].findIndex((th) => th.textContent === "Release");
  const rels = [...d.querySelectorAll("#obeya-list-body tbody tr")].map((r) => r.cells[at].textContent);
  assert.ok(rels.every((x) => x === "Unreadable"), "every release is unreadable, never no release: " + rels);
  const r457 = [...d.querySelectorAll("#obeya-list-body tbody tr")].find((r) => r.cells[0].textContent === "#457");
  assert.equal(r457?.cells[2].textContent, "audit-review", "a stage Obeya does not know is named by its word");
});

test("tickets by release that cannot be read say so in place of the rows, with a plain title", async (t) => {
  if (!JSDOM) return t.skip("the oracle's jsdom is not installed here (npm ci in the oracle folder)");
  const { d, ctx } = await openRoom("/?list=release&release=next", { releasesUnread: true });
  const { mountList } = await import(new URL("../dist/view/list.js", import.meta.url).href + "?r");
  mountList(ctx);
  const none = await until(() => d.querySelector("#obeya-list-body p.obeya-list-none"));
  assert.equal(none?.textContent, "The releases cannot be read now.");
  assert.equal(d.querySelectorAll("#obeya-list-body tbody tr").length, 0, "no row in a release it cannot read");
  assert.equal(d.querySelectorAll("#obeya-list-body .obeya-list-skel").length, 0, "no placeholder left waiting");
  assert.equal(d.getElementById("obeya-list-title").textContent, "Next");
});

test("the close button closes the list and the address drops it", async (t) => {
  if (!JSDOM) return t.skip("the oracle's jsdom is not installed here (npm ci in the oracle folder)");
  const { w, d, ctx } = await openRoom("/?list=chats");
  const { mountList } = await import(new URL("../dist/view/list.js", import.meta.url).href + "?c");
  mountList(ctx);
  await until(() => d.querySelectorAll("#obeya-list-body tbody tr").length);
  d.getElementById("obeya-list-close").click();
  await until(() => !d.getElementById("obeya-list").hasAttribute("open"));
  assert.equal(d.getElementById("obeya-list").hasAttribute("open"), false);
  assert.equal(w.location.search, "", "the address no longer names the list");
});

test("a search says Searching first, then the chats above the tickets; one that cannot be read says so", async (t) => {
  if (!JSDOM) return t.skip("the oracle's jsdom is not installed here (npm ci in the oracle folder)");
  const { w, d, ctx } = await openRoom("/");
  const { mountSearch } = await import(new URL("../dist/view/search.js", import.meta.url).href + "?s");
  mountSearch(ctx);
  const q = d.getElementById("obeya-q"), res = d.getElementById("obeya-results");
  q.value = "dark";
  q.dispatchEvent(new w.Event("input"));
  assert.ok(await until(() => res.querySelector(".obeya-searching")), "Searching shows while the words settle");
  await until(() => res.querySelector(".obeya-hit"));
  const heads = [...res.querySelectorAll(".obeya-res-head")].map((h) => h.textContent);
  assert.match(heads[0] ?? "", /^In your chats/);
  assert.match(heads[1] ?? "", /^Tickets/);
  const hits = [...res.querySelectorAll(".obeya-hit")];
  assert.ok(hits[0].querySelector(".obeya-where").textContent.startsWith("@ana in Dark mode"), "a line names who said it");
  assert.ok(hits[hits.length - 1].querySelector(".obeya-where").textContent.startsWith("0.9 Ripeä Ilves · "), "a ticket hit names its release");

  const down = await openRoom("/", { searchUnread: true });
  const s2 = await import(new URL("../dist/view/search.js", import.meta.url).href + "?s2");
  s2.mountSearch(down.ctx);
  const q2 = down.d.getElementById("obeya-q"), res2 = down.d.getElementById("obeya-results");
  q2.value = "track";
  q2.dispatchEvent(new down.w.Event("input"));
  await until(() => res2.querySelector(".obeya-res-none"));
  assert.equal(res2.querySelectorAll("p").length, 1);
  assert.equal(res2.querySelector("p").textContent, "Search cannot be read just now.", "never that nothing was found");
});

test("the menu region has one host: a button opens its menu, again closes it, and the buttons say which is open", async (t) => {
  if (!JSDOM) return t.skip("the oracle's jsdom is not installed here (npm ci in the oracle folder)");
  const { d, ctx } = await openRoom("/");
  const mega = await import(new URL("../dist/view/mega.js", import.meta.url).href + "?m");
  mega.mountMega(ctx);
  const box = d.getElementById("obeya-mega");
  d.getElementById("obeya-tasks-btn").click();
  const cols = await until(() => box.querySelectorAll(".obeya-mega-col .obeya-col-head b").length >= 7 && [...box.querySelectorAll(".obeya-mega-col")]);
  assert.equal(box.hidden, false);
  assert.equal(d.getElementById("obeya-tasks-btn").getAttribute("aria-expanded"), "true");
  const names = cols.map((c) => c.querySelector(".obeya-col-head b").textContent);
  assert.equal(names.length, 8, "a stage Obeya does not know adds Other");
  assert.equal(names[7], "Other");
  assert.ok(cols[7].classList.contains("obeya-s-other"));
  assert.match(cols[7].textContent, /#457.*audit-review/);
  // A menu another part draws opens in the same region, in place of Tasks.
  mega.openMega("milestones", (b) => { b.append(d.createElement("p")); });
  assert.equal(mega.megaOpen(), "milestones");
  assert.equal(d.getElementById("obeya-tasks-btn").getAttribute("aria-expanded"), "false");
  assert.equal(d.getElementById("obeya-milestones").getAttribute("aria-expanded"), "true");
  assert.equal(box.querySelectorAll(".obeya-mega-col").length, 0, "Tasks gave the region up");
  mega.closeMega();
  assert.equal(box.hidden, true);
  assert.equal(d.getElementById("obeya-scrim").hidden, true);
  assert.equal(d.getElementById("obeya-milestones").getAttribute("aria-expanded"), "false");
});

test("the link of a ticket that cannot be read opens it, under a base and without one", async (t) => {
  if (!JSDOM) return t.skip("the oracle's jsdom is not installed here (npm ci in the oracle folder)");
  const { mountList } = await import(new URL("../dist/view/list.js", import.meta.url).href);
  for (const [page, href] of [[PAGE, "/app/t/433"], [PAGE.replace(/<base [^>]*>/, ""), "#/t/433"]]) {
    const { d, ctx } = await openRoom("/?list=tasks", { leftOut: [{ issue: 433, why: "No answer." }] }, page);
    mountList(ctx);
    const a = await until(() => d.querySelector("#obeya-list-body a.obeya-ticket"));
    assert.deepEqual([a?.getAttribute("href"), a?.textContent], [href, "#433"]);
  }
});
