// The ticket's parts where an answer comes late, out of order, refused or
// odd (U4): a press filled into an epic's view after it is drawn, a pin on
// a chat with no ticket, a pin crossed by another reading of its chat, two
// readings of one ticket whose answers cross, a preview on the room's own
// origin, a chat or a view the annex refuses, a line of steps past any
// count, a name that starts outside the basic plane, and a view drawn
// again while the person reads it. The window is
// the oracle's jsdom, as the view test borrows it: under CI a missing one
// fails, on a checkout of one's own these tests say so and stay aside.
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

/** Whether the window is here to borrow; under CI its absence fails. @param {import("node:test").TestContext} t */
function windowOr(t) {
  if (JSDOM) return true;
  const why = "the oracle's jsdom is not installed here (npm ci --ignore-scripts in prototype/oracle)";
  if (process.env.CI) assert.fail(why + ", and under CI these tests must run");
  t.skip(why);
  return false;
}

const PAGE = `<!doctype html><html><head><base href="/app/"></head><body>
<div class="obeya-page"><aside class="obeya-log" id="obeya-log"></aside>
<section class="obeya-chat"><div class="obeya-topic" id="obeya-topic"></div><div class="obeya-progress" id="obeya-progress" hidden></div></section></div>
<dialog class="obeya-sheet" id="obeya-sheet"></dialog></body></html>`;

const view = (n, text, extra = {}) => ({
  issue: n,
  title: "Ticket " + n,
  url: "https://example.com/acme/acme-web/issues/" + n,
  state: { kind: "running", says: "Being worked on" },
  logbook: [{ at: 1796679172, who: "alice", kind: "opened", text: "" }],
  progress: { stages: null, detail: { at: 3, tone: "prod", ticks: null, rows: [[{ kind: "what", text: "Writing the code" }]] } },
  text,
  stage: "build",
  ...extra,
});

let mods = null;
/** Puts a window's names where the kit's Solid looks for them when it loads. */
function globalsOf(w) {
  for (const k of ["window", "document", "Node", "Element", "HTMLElement", "DocumentFragment", "Text", "Comment", "SVGElement", "MutationObserver", "Event", "MouseEvent"]) {
    globalThis[k] = w[k] ?? w;
  }
  globalThis.window = w;
  globalThis.document = w.document;
}

const load = async () => {
  if (mods) return mods;
  if (!globalThis.document) globalsOf(new JSDOM("<!doctype html><html><body></body></html>", { url: "http://127.0.0.1:9/app/" }).window);
  const at = (name) => import(new URL("../dist/view/" + name + ".js", import.meta.url).href);
  const [ticket, topic, log, progress, preview] = await Promise.all([at("ticket"), at("topic"), at("log"), at("progress"), at("preview")]);
  mods = { ticket, topic, log, progress, preview };
  return mods;
};

/**
 * Opens the room at `path` with a source that answers from `answers`: a
 * value is the body of an ok answer, a function is called with the path
 * and gives the answer or a promise of it.
 */
async function openRoom(path, answers) {
  const dom = new JSDOM(PAGE, { url: "http://127.0.0.1:9/app" + path, pretendToBeVisual: true });
  const w = dom.window;
  globalsOf(w);
  w.HTMLDialogElement.prototype.showModal = function () { this.open = true; };
  w.HTMLDialogElement.prototype.close = function () { this.open = false; this.dispatchEvent(new w.Event("close")); };
  const answer = (method, p) => {
    const a = answers[method + " " + p] ?? answers[p];
    if (typeof a === "function") return Promise.resolve(a(p));
    return Promise.resolve(a !== undefined ? { ok: true, status: 200, body: a } : { ok: false, status: 404, body: null });
  };
  const source = { get: (p) => answer("GET", p), request: (m, p) => answer(m, p) };
  const notes = [];
  const ctx = { document: w.document, store: { state: { login: "alice", phase: "ready" } }, source, toast: (t) => notes.push(t), confirm: async () => false };
  const m = await load();
  m.ticket.mountTicket(ctx);
  m.topic.mountTopic(ctx);
  m.log.mountLog(ctx);
  m.progress.mountProgress(ctx);
  const until = async (cond) => {
    for (let i = 0; i < 100; i++) {
      const v = cond();
      if (v) return v;
      await new Promise((r) => setTimeout(r, 20));
    }
    return null;
  };
  return { w, d: w.document, ctx, until, notes, m };
}

test("a press the seam fills late into an epic's view comes into the view, under its head", async (t) => {
  if (!windowOr(t)) return;
  const { d, until, m } = await openRoom("/t/421?view=ticket", {
    "/t/421": { chat: { cid: "e421", helper: "Karpalo", title: "Epic", kind: "epic", ticket: 421, pinned: false } },
    "/t/421/view": view(421, "An epic."),
    "/tickets": { tickets: [{ n: 421, title: "Epic", isEpic: true, stage: "build" }] },
  });
  let late = null;
  m.ticket.pinActions((n, row) => {
    if (n !== 421) return;
    late = () => {
      const b = row.ownerDocument.createElement("button");
      b.textContent = "Late press";
      row.append(b);
    };
  });
  const sheet = d.getElementById("obeya-sheet");
  assert.ok(await until(() => sheet.open && sheet.querySelector(".obeya-sheet-body .obeya-sheet-text")), "the epic's view is drawn");
  assert.equal(sheet.querySelector(".obeya-sheet-pin"), null, "no pin while it has nothing in it");
  late();
  const press = await until(() => [...d.querySelectorAll("button")].find((b) => b.textContent === "Late press" && b.isConnected && sheet.contains(b)));
  assert.ok(press, "the late press is in the view");
  const pin = press.closest(".obeya-sheet-pin");
  assert.equal(pin.previousElementSibling, sheet.querySelector(".obeya-sheet-head"));
  sheet.querySelector(".obeya-close").click();
  assert.equal(sheet.children.length, 0, "close clears the pin that came late too");
});

test("pinning a chat with no ticket yet redraws its head as the annex now has it", async (t) => {
  if (!windowOr(t)) return;
  let pinned = false;
  const { d, until } = await openRoom("/c/d1", {
    "/chats/d1": () => ({ ok: true, status: 200, body: { chat: { cid: "d1", helper: "Karpalo", kind: "wizard", filed: null, title: "A draft", pinned } } }),
    "POST /chats/d1/pin": () => {
      pinned = true;
      return { ok: true, status: 200, body: { pinned: true } };
    },
  });
  const pin = await until(() => d.querySelector('#obeya-topic .obeya-act[aria-pressed="false"]'));
  assert.equal(pin.title, "Pin to top");
  pin.click();
  const after = await until(() => d.querySelector('#obeya-topic .obeya-act[aria-pressed="true"]'));
  assert.ok(after, "the head says the chat is pinned");
  assert.equal(after.title, "Unpin");
});

test("of two readings of one ticket whose answers cross, the latest is drawn", async (t) => {
  if (!windowOr(t)) return;
  const waiting = [];
  let first = true;
  const { d, until, m } = await openRoom("/t/427", {
    "/t/427": { chat: { cid: "w427", helper: "Karpalo", title: "Wizard", kind: "ticket", ticket: 427, pinned: false } },
    "/tickets": { tickets: [{ n: 427, title: "Wizard", stage: "build" }] },
    "/t/427/view": () => {
      if (first) {
        first = false;
        return { ok: true, status: 200, body: view(427, "first reading") };
      }
      return new Promise((res) => waiting.push(res));
    },
  });
  const text = () => d.querySelector("#obeya-log .obeya-log-text")?.textContent ?? "";
  assert.ok(await until(() => text().includes("first reading")));
  m.topic.ticketChanged(d);
  assert.ok(await until(() => waiting.length === 1), "the first reading asked");
  m.topic.ticketChanged(d);
  assert.ok(await until(() => waiting.length === 2), "the second reading asked while the first waits");
  waiting[1]({ ok: true, status: 200, body: view(427, "NEW after the second press") });
  assert.ok(await until(() => text().includes("NEW")));
  waiting[0]({ ok: true, status: 200, body: view(427, "OLD before the second press") });
  await new Promise((r) => setTimeout(r, 60));
  assert.match(text(), /NEW after the second press/, "the older answer, come last, is not drawn");
});

test("a preview on the room's own origin is never framed", async (t) => {
  if (!windowOr(t)) return;
  const { d, ctx, m } = await openRoom("/", {});
  assert.equal(m.preview.servedAt("http://127.0.0.1:9/evil", "http://127.0.0.1:9"), null);
  assert.equal(m.preview.servedAt("https://uat-1.example/", "http://127.0.0.1:9").host, "uat-1.example");
  m.preview.openPreview(ctx, "http://127.0.0.1:9/app/", 427);
  assert.equal(d.querySelector("dialog.obeya-preview iframe"), null, "no frame on the room's origin");
  m.preview.openPreview(ctx, "https://uat-1.example/", 427);
  assert.ok(d.querySelector("dialog.obeya-preview iframe"), "another origin is framed");
  const v = m.topic.readView(view(427, "", { tryIt: { url: "http://127.0.0.1:9/x" } }));
  assert.equal(m.log.logModel(v, null, 0, "http://127.0.0.1:9").preview, null, "nor in the logbook");
});

test("a chat or a view the annex refuses says why, never nothing", async (t) => {
  if (!windowOr(t)) return;
  const gone = (p) => ({ ok: false, status: 404, body: { error: "No such ticket." }, p });
  const a = await openRoom("/t/427?view=ticket", { "/t/427": gone, "/t/427/view": gone, "/tickets": () => ({ ok: true, status: 200, body: "not json" }) });
  assert.ok(await a.until(() => a.d.querySelector("#obeya-topic .obeya-topic-title")?.textContent === "No such ticket."), "the head says the annex's word");
  assert.ok(await a.until(() => a.d.querySelector("#obeya-log .obeya-no-comments")?.textContent === "No such ticket."), "the logbook too");
  assert.equal(a.d.querySelector("#obeya-sheet .obeya-no-comments")?.textContent, "No such ticket.");
  const b = await openRoom("/c/x9", {});
  assert.ok(await b.until(() => b.d.querySelector("#obeya-topic .obeya-topic-title")?.textContent === "This chat is not here."));
  const c = await openRoom("/c/x9", { "/chats/x9": () => ({ ok: false, status: 0, body: null }) });
  assert.ok(await c.until(() => c.d.querySelector("#obeya-topic .obeya-topic-title")?.textContent === "Cannot read the factory now."));
});

test("a line of steps past any count is not drawn, and an initial keeps its whole letter", async (t) => {
  if (!windowOr(t)) return;
  const { m } = await openRoom("/", {});
  const v = m.topic.readView(view(427, "", { progress: { stages: null, detail: { at: 3, tone: "prod", ticks: { at: -5, total: 3000000 }, rows: [] } } }));
  assert.equal(v.detail.ticks, null);
  assert.deepEqual(m.topic.readView(view(427, "", { progress: { detail: { ticks: { at: 2, total: 11 }, rows: [] } } })).detail.ticks, { at: 2, total: 11 });
  assert.equal(m.topic.initial("\u{1F600}bob"), "\u{1F600}");
  assert.equal(m.topic.initial("alice"), "A");
});

test("the ticket view drawn again keeps its details open", async (t) => {
  if (!windowOr(t)) return;
  const { d, until, m } = await openRoom("/t/427?view=ticket", {
    "/t/427": { chat: { cid: "w427", helper: "Karpalo", title: "Wizard", kind: "ticket", ticket: 427, pinned: false } },
    "/t/427/view": view(427, "Text."),
    "/tickets": { tickets: [{ n: 427, title: "Wizard", stage: "build" }] },
  });
  const more = await until(() => d.querySelector("#obeya-sheet details.obeya-pin-more"));
  more.open = true;
  m.topic.useWorld({ document: d }).hideLog(true);
  const again = await until(() => (d.querySelector("#obeya-sheet details.obeya-pin-more") !== more ? d.querySelector("#obeya-sheet details.obeya-pin-more") : null));
  assert.notEqual(again, more, "drawn again");
  assert.equal(again.open, true, "still open");
});

test("a pin keeps its answer when another reading of the chat lands while it is on its way", async (t) => {
  if (!windowOr(t)) return;
  let pinned = false;
  let postDone = null;
  const { d, until, m } = await openRoom("/c/d1", {
    "/chats/d1": () => ({ ok: true, status: 200, body: { chat: { cid: "d1", helper: "Karpalo", kind: "wizard", filed: null, title: "A draft", pinned } } }),
    "POST /chats/d1/pin": () => new Promise((res) => {
      postDone = () => {
        pinned = true;
        res({ ok: true, status: 200, body: { pinned: true } });
      };
    }),
  });
  const pin = await until(() => d.querySelector('#obeya-topic .obeya-act[aria-pressed="false"]'));
  pin.click();
  await until(() => postDone);
  // Another press reads the chat again while the pin is on its way.
  m.topic.ticketChanged(d);
  await new Promise((r) => setTimeout(r, 60));
  postDone();
  const after = await until(() => d.querySelector('#obeya-topic .obeya-act[aria-pressed="true"]'));
  assert.ok(after, "the head says what the annex now has");
  assert.equal(after.title, "Unpin");
});
