// The ticket's parts mounted together under a browser's own window (U4):
// the chat's head, the logbook, the progress and the ticket view, reading
// one ticket from a source of the test's own. The head's title opens the
// view, the presses' seam fills the pin's row, and the view's close takes
// it out of the address. The window is the oracle's jsdom, as the view
// test borrows it: under CI a missing one fails, on a checkout of one's
// own without the oracle these tests say so and stay aside.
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

const ANSWERS = {
  "/t/427": { chat: { cid: "w4z7rdk2a", helper: "Karpalo", title: "Wizard keeps answers across a reload", kind: "ticket", ticket: 427, filed: null, pinned: true } },
  "/t/427/view": {
    issue: 427,
    title: "Wizard keeps answers across a reload",
    url: "https://example.com/acme/acme-web/issues/427",
    state: { kind: "running", says: "Being worked on" },
    logbook: [
      { at: 1796679172, who: "alice", kind: "opened", text: "Wizard keeps answers across a reload" },
      { at: 1796751172, who: "tehas", kind: "", text: "Plan agreed." },
      { at: 1796758372, who: "alice", kind: "", text: "Thanks." },
    ],
    progress: {
      stages: ["idea", "line", "plan", "prod", "review", "ship"].map((key, i) => ({ key, name: key, mark: i < 3 ? "done" : i === 3 ? "now" : "todo", fact: { text: i === 3 ? "step 6 of 11" : "" } })),
      detail: { at: 3, tone: "prod", ticks: null, rows: [[{ kind: "what", text: "Writing the code" }]] },
    },
    text: "Keep the answers <b>across</b> a reload.",
    changes_unread: true,
    tryIt: { url: "https://uat-1.example/" },
    stage: "build",
    frozen: true,
  },
  "/tickets": { tickets: [{ n: 427, title: "Wizard keeps answers across a reload", stage: "build", release: "next", labels: ["enhancement"], author: "alice", says: "Being worked on" }] },
};

async function openRoom(answers = ANSWERS) {
  const dom = new JSDOM(PAGE, { url: "http://127.0.0.1:9/app/t/427", pretendToBeVisual: true });
  const w = dom.window;
  for (const k of ["window", "document", "Node", "Element", "HTMLElement", "DocumentFragment", "Text", "Comment", "SVGElement", "MutationObserver", "Event", "MouseEvent"]) {
    globalThis[k] = w[k] ?? w;
  }
  globalThis.window = w;
  globalThis.document = w.document;
  w.HTMLDialogElement.prototype.showModal = function () { this.open = true; };
  w.HTMLDialogElement.prototype.close = function () { this.open = false; this.dispatchEvent(new w.Event("close")); };
  const asked = [];
  const answer = (path) => {
    asked.push(path);
    const body = answers[path];
    return Promise.resolve(body ? { ok: true, status: 200, body } : { ok: false, status: 404, body: null });
  };
  const source = { get: answer, request: (_m, path) => answer(path) };
  const notes = [];
  const ctx = { document: w.document, store: { state: { login: "alice", phase: "ready" } }, source, toast: (t) => notes.push(t), confirm: async () => false };
  const load = (name) => import(new URL("../dist/view/" + name + ".js", import.meta.url).href);
  const [ticket, topic, log, progress] = await Promise.all([load("ticket"), load("topic"), load("log"), load("progress")]);
  // One fill for the whole run: the modules are shared between the tests.
  ticket.pinActions((n, row) => {
    if (row.children.length) return;
    const b = w.document.createElement("button");
    b.className = "obeya-btn";
    b.textContent = "Hold #" + n;
    row.append(b);
  });
  ticket.mountTicket(ctx);
  topic.mountTopic(ctx);
  log.mountLog(ctx);
  progress.mountProgress(ctx);
  const d = w.document;
  const route = () => {
    const l = w.location;
    return (l.pathname.startsWith("/app") ? l.pathname.slice(4) : l.pathname) + l.search + l.hash;
  };
  const until = async (cond) => {
    for (let i = 0; i < 100; i++) {
      const v = cond();
      if (v) return v;
      await new Promise((r) => setTimeout(r, 20));
    }
    return null;
  };
  return { w, d, route, until, asked };
}

test("a ticket's chat draws its head, its logbook and its progress from one reading", async (t) => {
  if (!windowOr(t)) return;
  const { d, until, asked } = await openRoom();
  const open = await until(() => d.querySelector("#obeya-topic .obeya-topic-top > h2.obeya-topic-title > .obeya-topic-open"));
  assert.ok(open, "the title is the press that opens the ticket");
  assert.equal(open.textContent.trim(), "#427 Wizard keeps answers across a reload");
  const names = [...d.querySelectorAll("#obeya-topic .obeya-topic-top > .obeya-act")].map((b) => b.title);
  assert.deepEqual(names, ["Prioritize #427 in Milestones", "Unpin", "Remove chat"]);
  const tl = await until(() => d.querySelector("#obeya-log .obeya-log-tl"));
  assert.equal(tl.children.length, 2, "the opening heads the logbook; the comments follow");
  assert.ok(d.querySelector(".obeya-page").classList.contains("obeya-has-log"));
  assert.match(d.querySelector("#obeya-log .obeya-log-text").innerHTML, /&lt;b&gt;across&lt;\/b&gt;/, "the text is escaped, never taken raw");
  assert.equal(d.getElementById("obeya-log").lastElementChild.getAttribute("aria-label"), "Preview of #427");
  const box = d.getElementById("obeya-progress");
  assert.equal(box.hidden, false);
  assert.equal(box.querySelectorAll(".obeya-progress-in.obeya-compact .obeya-sn").length, 6);
  assert.ok(box.querySelector(".obeya-frozen .obeya-session-btn"), "frozen, with the session a press away");
  assert.equal(box.querySelector(".obeya-pending").textContent, "The pull requests cannot be read now.");
  assert.equal(asked.filter((p) => p === "/t/427/view").length, 1, "the parts share one reading of the view");
});

test("the title opens the ticket view, the seam fills its pin's row, and close takes the view out of the address", async (t) => {
  if (!windowOr(t)) return;
  const { d, route, until } = await openRoom();
  (await until(() => d.querySelector(".obeya-topic-open"))).click();
  assert.equal(route(), "/t/427?view=ticket");
  const sheet = d.getElementById("obeya-sheet");
  const pin = await until(() => sheet.open && sheet.querySelector(".obeya-sheet-pin"));
  assert.ok(pin, "the view opens with its pin");
  assert.equal(pin.previousElementSibling, sheet.querySelector(".obeya-sheet-head"));
  assert.equal(pin.nextElementSibling, sheet.querySelector(".obeya-sheet-body"));
  assert.ok(pin.firstElementChild.matches(".obeya-progress"));
  assert.equal(pin.querySelector("details.obeya-pin-more > summary").textContent, "Details");
  const row = pin.lastElementChild;
  assert.ok(row.matches('.obeya-t-actions.obeya-in-sheet[role="group"][aria-label="Actions"]'));
  assert.equal(row.textContent, "Hold #427", "the presses' seam filled the row");
  assert.ok(row.previousElementSibling.matches(".obeya-pending"));
  const heads = [...sheet.querySelectorAll(".obeya-sheet-sec h3")].map((h) => h.textContent);
  assert.deepEqual(heads, ["Ticket", "Comments (2)"]);
  sheet.querySelector(".obeya-close").click();
  assert.equal(sheet.open, false);
  assert.equal(route(), "/t/427");
  assert.equal(sheet.children.length, 0, "it clears what it drew");
});

test("the logbook's link to the ticket a duplicate names has that ticket's address", async (t) => {
  if (!windowOr(t)) return;
  const view = ANSWERS["/t/427/view"];
  const closed = { at: 1796758400, who: "alice", kind: "closed", reason: "duplicate", of: 432 };
  const { d, until } = await openRoom({ ...ANSWERS, "/t/427/view": { ...view, logbook: [...view.logbook, closed] } });
  const a = await until(() => d.querySelector("#obeya-log .obeya-log-dup a"));
  assert.deepEqual([a?.getAttribute("href"), a?.textContent], ["/app/t/432", "#432"]);
});
