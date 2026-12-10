// The page the account menu, the tour and the debug output are tried on:
// the entry page's landmarks for them, under a base as the fixture serves
// it, in the oracle's jsdom with the browser stand-ins the oracle's own
// harness gives (a dialog that opens, a copy command that is recorded),
// and a fake source that answers as the annex would and keeps every ask.
// Not a test of its own: the u8 tests borrow it.
import { createRequire } from "node:module";
import assert from "node:assert/strict";

const requireFromOracle = createRequire(new URL("../prototype/oracle/package.json", import.meta.url));
let JSDOM = null;
try {
  JSDOM = requireFromOracle("jsdom").JSDOM;
} catch {
  // Not installed: windowOr says what that means here.
}

/**
 * Whether the window is here to borrow: under CI a missing jsdom fails,
 * on a checkout of one's own the test stays aside, as view.test.mjs does.
 * @param {import("node:test").TestContext} t
 */
export function windowOr(t) {
  if (JSDOM) return true;
  const why = "the oracle's jsdom is not installed here (npm ci --ignore-scripts in prototype/oracle)";
  if (process.env.CI) assert.fail(why + ", and under CI these tests must run");
  t.skip(why);
  return false;
}

const PAGE = `<!doctype html><html><head><base href="/app/"></head><body>
<header><nav>
<button class="obeya-nav-btn" id="obeya-tasks-btn" type="button" aria-expanded="false"></button>
<button class="obeya-nav-btn" id="obeya-pins-btn" type="button" aria-expanded="false"></button>
</nav>
<div class="obeya-search" id="obeya-search"></div>
<div class="obeya-usermenu" id="obeya-usermenu">
<button class="obeya-user" id="obeya-user" type="button" aria-haspopup="menu" aria-expanded="false"></button>
<div class="obeya-user-pop" id="obeya-user-pop" role="menu" hidden></div>
</div></header>
<div class="obeya-mega" id="obeya-mega" hidden></div>
<section class="obeya-needs" id="obeya-needs"></section><div class="obeya-panes"></div>
<section class="obeya-chat"><form id="obeya-compose"><textarea id="obeya-box"></textarea></form>
<section class="obeya-acts-panel"><div id="obeya-presses"></div></section></section>
<dialog id="obeya-sheet"></dialog><dialog id="obeya-confirm"></dialog><dialog id="obeya-tour"></dialog>
</body></html>`;

/**
 * Opens the page and hands back its window, a context for the mounts and
 * what the context saw. `answers` maps "METHOD path" to the annex's answer
 * ({ status, body }), or to a function of the ask's body. `store` names
 * the page store's fields as app.ts set them from /state.
 * @param {Record<string, unknown>} answers @param {Record<string, unknown>} [store]
 */
export async function openPage(answers, store = {}) {
  const dom = new JSDOM(PAGE, { url: "http://127.0.0.1:9/app/", pretendToBeVisual: true });
  const w = dom.window;
  for (const k of ["window", "document", "Node", "Element", "HTMLElement", "DocumentFragment", "Text", "Comment", "SVGElement", "MutationObserver", "Event", "MouseEvent"]) {
    globalThis[k] = w[k] ?? w;
  }
  globalThis.window = w;
  globalThis.document = w.document;
  // The oracle harness's stand-ins: jsdom has no modal dialog and no copy.
  w.HTMLDialogElement.prototype.showModal = function () { this.open = true; };
  w.HTMLDialogElement.prototype.close = function () { this.open = false; this.dispatchEvent(new w.Event("close")); };
  w.Element.prototype.scrollIntoView = function () {};
  const copied = [];
  w.document.execCommand = (cmd) => {
    const f = w.document.querySelector("textarea.obeya-copy-field[readonly]");
    if (cmd === "copy" && f) copied.push(f.value);
    return cmd === "copy";
  };
  const asks = [];
  const answer = (method, path, body) => {
    asks.push({ method, path, body });
    const a = answers[method + " " + path];
    const got = typeof a === "function" ? a(body) : a;
    if (got === undefined) return Promise.resolve({ ok: false, status: 404, body: { error: "This is not here." } });
    const status = got.status ?? 200;
    return new Promise((done) => setTimeout(() => done({ ok: status >= 200 && status < 300, status, body: got.body ?? null }), 5));
  };
  const toasts = [];
  const confirms = [];
  const ctx = {
    document: w.document,
    store: { state: { login: "ana", factory: "acme-web", phase: "ready", needs: [], experimental: false, toured: null, canFile: false, ...store }, actions: { patch(p) { Object.assign(ctx.store.state, p); } } },
    source: { request: answer, get: (path) => answer("GET", path) },
    toast: (text) => toasts.push(text),
    yes: true,
    confirm(ask) {
      confirms.push(ask);
      return Promise.resolve(ctx.yes);
    },
  };
  const route = () => {
    const l = w.location;
    const at = l.pathname.startsWith("/app") ? l.pathname.slice(4) : l.pathname;
    return (at || "/") + l.search + l.hash;
  };
  const settled = (ms = 30) => new Promise((r) => setTimeout(r, ms));
  const $ = (s) => w.document.querySelector(s);
  const $$ = (s) => [...w.document.querySelectorAll(s)];
  const byText = (s, text) => $$(s).find((e) => e.textContent.includes(text));
  return { w, d: w.document, ctx, asks, toasts, confirms, copied, route, settled, $, $$, byText };
}

/** The built module of a part. @param {string} name */
export const part = (name) => import(new URL("../dist/view/" + name + ".js", import.meta.url).href);
