// What the actions row's tests in a window share: the oracle's jsdom, the
// built row, a page with the chat's landmarks and a fake annex, and the
// sample factory the row is drawn from. Not a test of its own.
import { createRequire } from "node:module";

const requireFromOracle = createRequire(new URL("../prototype/oracle/package.json", import.meta.url));
let found = null;
try {
  found = requireFromOracle("jsdom").JSDOM;
} catch {
  // The pages step installs the oracle; a bare checkout has no window to borrow.
}
export const JSDOM = found;
export const NO_WINDOW = "the oracle's jsdom is not installed here (npm ci in the oracle folder)";

// The vendored Solid reads a document as it loads: the view's modules load
// under a window.
if (JSDOM) {
  const w = new JSDOM("<!doctype html><body></body>").window;
  globalThis.window ??= w;
  globalThis.document ??= w.document;
}
export const acts = JSDOM ? await import(new URL("../dist/view/acts.js", import.meta.url).href) : {};

export const SLOTS = [
  { slot: "current", title: "0.8 Hiljainen Hirvi", units: [{ pin: { issue: 440 } }] },
  { slot: "next", title: "0.9 Ripeä Ilves", units: [{ pin: { epic: 412 } }, { pin: { epic: 415 } }, { pin: { epic: 421 } }] },
  { slot: "backlog", title: "0.10 Kirkas Kettu", units: [{ pin: { epic: 430 } }, { pin: { issue: 455 } }] },
];
export const T = (n, stage, more = {}) => ({ n, title: "Ticket " + n, stage, release: "backlog", epic: null, isEpic: false, parts: [], hold: null, ...more });
export const TICKETS = [
  T(455, "queue"),
  T(431, "stop", { epic: 430 }),
  T(424, "review", { epic: 421, release: "next" }),
  T(415, "queue", { isEpic: true, parts: [416, 418, 419, 420], release: "next" }),
  T(416, "ship", { epic: 415, release: "next" }),
  T(418, "stop", { epic: 415, release: "next" }),
  T(419, "queue", { epic: 415, release: "next" }),
  T(420, "queue", { epic: 415, release: "next" }),
];
export const CLOSE = (enabled = true, why = null) => ({ kind: "close", text: "Close", enabled, why, reasons: ["completed", "not_planned", "duplicate"] });
export const VIEWS = {
  455: { stage: "queue", actions: [{ kind: "top", text: "Move to the front", enabled: true }, { kind: "hold", text: "Hold", enabled: true }, CLOSE()] },
  431: { stage: "stop", actions: [{ kind: "retry", text: "Try again", enabled: true }, { kind: "hold", text: "Hold", enabled: true }, CLOSE()] },
  424: {
    stage: "review",
    tryIt: { url: "https://uat-454.example/" },
    actions: [{ kind: "hold", text: "Hold", enabled: true }, CLOSE()],
    progress: { detail: { rows: [[{ kind: "what" }], [{ kind: "link", href: "https://example.com/pull/454" }]] } },
  },
  415: { actions: [{ kind: "top", text: "Move to the front", enabled: true }, CLOSE(false, "Epic #415 has 3 open tickets. Close them first.")] },
};

/** A page with the chat's landmarks at `path` under its base, and a fake annex. */
export async function openPage(answers, path = "t/455") {
  const dom = new JSDOM(`<!doctype html><html><head><base href="/app/"></head><body>
<div id="obeya-stream"></div><textarea id="obeya-box"></textarea>
<section class="obeya-acts-panel"><div class="obeya-t-actions obeya-presses" id="obeya-presses" role="group" aria-label="Actions" hidden></div></section>
<dialog id="obeya-sheet"></dialog><dialog id="obeya-closing"></dialog><dialog id="obeya-confirm"></dialog></body></html>`, { url: "http://127.0.0.1:9/app/" + path, pretendToBeVisual: true });
  const w = dom.window;
  for (const k of ["window", "document", "Node", "Element", "HTMLElement", "DocumentFragment", "Text", "Comment", "SVGElement", "MutationObserver", "Event", "MouseEvent"]) globalThis[k] = w[k] ?? w;
  // jsdom has no modal dialogs: the page's own stand-in, as the oracle's.
  w.HTMLDialogElement.prototype.showModal = function () { this.open = true; };
  w.HTMLDialogElement.prototype.close = function () { if (this.open) { this.open = false; this.dispatchEvent(new w.Event("close")); } };
  const opened = [];
  w.open = (...args) => { opened.push(args); return null; };
  const asked = [];
  const source = {
    request: async (method, p, body) => {
      asked.push([method, p, body]);
      return answers(method, p, body);
    },
  };
  source.get = (p) => source.request("GET", p);
  const toasts = [];
  const needs = [];
  const ctx = { document: w.document, store: { state: { needs: [] }, actions: { patch: (p) => needs.push(p) } }, source, toast: (t) => toasts.push(t), confirm: async () => false };
  return { w, d: w.document, ctx, asked, toasts, needs, opened };
}
export const ok = (body) => ({ ok: true, status: 200, body });
export const LOST = { ok: false, status: 0, body: null };
export const settled = () => new Promise((r) => setTimeout(r, 30));
export const until = async (fn, ms = 2000) => {
  for (let t = 0; t < ms; t += 10) {
    const v = fn();
    if (v) return v;
    await new Promise((r) => setTimeout(r, 10));
  }
  return fn();
};
/** The default world's answers, with `over` first. */
export const fixture = (over = () => null) => async (method, path, body) =>
  over(method, path, body)
  ?? (path === "/tickets" ? ok({ tickets: TICKETS })
    : path === "/releases" ? ok({ slots: SLOTS })
    : path === "/state" ? ok({ needs: [] })
    : /^\/t\/\d+\/view$/.test(path) ? ok(VIEWS[+path.split("/")[2]] ?? { actions: [] })
    : ok({ said: "done" }));
/** A row's presses as the person reads them, More actions aside. */
export const shown = (row) =>
  [...row.children].filter((k) => !k.matches(".obeya-more")).map((k) => (k.querySelector("select") ? "Release[" + k.querySelector("select").options.length + "]" : k.textContent.trim()));
