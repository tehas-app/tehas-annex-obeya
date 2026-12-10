// Removing a chat asks in the page's dialog with presses that are elements
// with their own listeners; the head draws that question itself and does
// not wait on the page's confirm.
import { createRequire } from "node:module";
import test from "node:test";
import assert from "node:assert/strict";

const requireFromOracle = createRequire(new URL("../prototype/oracle/package.json", import.meta.url));
let JSDOM = null;
try {
  JSDOM = requireFromOracle("jsdom").JSDOM;
} catch {
  // The pages step installs the oracle; a bare checkout has no window to borrow.
}
const NO_WINDOW = "the oracle's jsdom is not installed here (npm ci in the oracle folder)";

const PAGE = `<!doctype html><html><head><base href="/app/"></head><body>
<section class="obeya-chat"><div class="obeya-topic" id="obeya-topic"></div></section>
<dialog class="obeya-confirm" id="obeya-confirm" aria-labelledby="obeya-confirm-title"></dialog></body></html>`;

const SLOTS = [
  { slot: "next", title: "0.9 Ripeä Ilves" },
  { slot: "backlog", title: "0.10 Kirkas Kettu" },
];
const chat = (n) => ({ chat: { cid: "k3m9x2a7b", helper: "Karpalo", title: "Ticket " + n, kind: "ticket", ticket: n, filed: null, pinned: false } });
const view = (n, stage) => ({ issue: n, title: "Ticket " + n, url: "", state: { kind: "running", says: "" }, logbook: [], progress: null, text: "", stage });
const TICKETS = [
  { n: 431, title: "Ticket 431", stage: "stop", release: "backlog", epic: 430 },
  { n: 455, title: "Ticket 455", stage: "queue", release: "backlog", epic: null },
  { n: 416, title: "Ticket 416", stage: "ship", release: "next", epic: 415 },
];

async function openHead(n, { releases = { ok: true, status: 200, body: { slots: SLOTS } }, find, confirm = async () => false, more = () => null } = {}) {
  const dom = new JSDOM(PAGE, { url: "http://127.0.0.1:9/app/t/" + n, pretendToBeVisual: true });
  const w = dom.window;
  w.HTMLDialogElement.prototype.showModal = function () { this.open = true; };
  w.HTMLDialogElement.prototype.close = function () { if (this.open) { this.open = false; this.dispatchEvent(new w.Event("close")); } };
  for (const k of ["window", "document", "Node", "Element", "HTMLElement", "DocumentFragment", "Text", "Comment", "SVGElement", "MutationObserver", "Event", "MouseEvent"]) globalThis[k] = w[k] ?? w;
  const asked = [];
  const answer = (method, path) => {
    asked.push([method, path]);
    const o = more(method, path);
    if (o) return Promise.resolve(o);
    if (path === "/releases") return Promise.resolve(releases);
    const body = path === "/t/" + n ? chat(n) : path === "/t/" + n + "/view" ? view(n, TICKETS.find((x) => x.n === n)?.stage ?? "queue") : path === "/tickets" ? { tickets: TICKETS } : null;
    return Promise.resolve(body ? { ok: true, status: 200, body } : { ok: false, status: 404, body: null });
  };
  const source = { get: (p) => answer("GET", p), request: (m, p) => answer(m, p) };
  const toasts = [];
  const ctx = { document: w.document, store: { state: { login: "alice" } }, source, toast: (x) => toasts.push(x), confirm };
  const topic = await import(new URL("../dist/view/topic.js", import.meta.url).href);
  topic.mountTopic(ctx, find);
  const until = async (fn) => {
    for (let i = 0; i < 150; i++) {
      const v = fn();
      if (v) return v;
      await new Promise((r) => setTimeout(r, 10));
    }
    return fn();
  };
  return { w, d: w.document, topic, toasts, asked, until };
}

/** A finder with the seams given, and a record of each call. */
function seams(given) {
  const calls = [];
  const find = async (name) => {
    const fn = given[name];
    return fn ? (...args) => { calls.push([name, ...args]); return fn(...args); } : null;
  };
  return { find, calls };
}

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

test("removing a chat asks in the page's dialog, and its press removes it", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const s = seams({ reloadChats: () => {} });
  // A confirm that never answers: the head's question must not wait on it.
  const never = () => new Promise(() => {});
  const { d, toasts, asked, until } = await openHead(455, { find: s.find, confirm: never, more: (m) => (m === "DELETE" ? { ok: true, status: 200, body: {} } : null) });
  (await until(() => d.querySelector('#obeya-topic .obeya-act[aria-label="Remove chat"]'))).click();
  const dlg = d.getElementById("obeya-confirm");
  const yes = await until(() => dlg.open && dlg.querySelector(".obeya-btn.obeya-danger"));
  assert.ok(yes, "the question is in the page's dialog");
  assert.equal(dlg.querySelector("h2#obeya-confirm-title")?.textContent, "Remove this chat?");
  assert.match(dlg.textContent, /not part of #455 or its logbook/);
  assert.equal(yes.textContent, "Remove chat");
  yes.click();
  await until(() => toasts.includes("The chat is removed."));
  assert.equal(dlg.open, false, "the dialog closes");
  assert.ok(asked.some(([m, p]) => m === "DELETE" && p === "/chats/k3m9x2a7b"), "and the chat is removed");
});

test("keeping the chat removes nothing", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const { d, asked, until } = await openHead(455, { confirm: () => new Promise(() => {}) });
  (await until(() => d.querySelector('#obeya-topic .obeya-act[aria-label="Remove chat"]'))).click();
  const dlg = d.getElementById("obeya-confirm");
  const no = await until(() => dlg.open && [...dlg.querySelectorAll(".obeya-btn")].find((b) => b.textContent === "Keep it"));
  no.click();
  await new Promise((r) => setTimeout(r, 30));
  assert.equal(dlg.open, false);
  assert.ok(!asked.some(([m]) => m === "DELETE"));
});
