// The built driver: Obeya in fixture mode at OBEYA_BASE_URL (the spec,
// section 13). Each page is the server's own shell for the address, in
// jsdom with its scripts not run; the page's modules are imported here in
// Node, as they are served, and started against that document with a fetch
// that resolves the page's paths against the server and says where a press
// comes from, as a browser would.
//
// The islands are drawn by the tehas kit's Solid, which works on the
// globals a browser has (document, window, HTMLElement, customElements,
// fetch). So each page sets them to its own jsdom window before its
// modules load, and imports the modules afresh (fresh.js), as a browser
// loads them once per page.

import path from "node:path";
import { register } from "node:module";
import { fileURLToPath, pathToFileURL } from "node:url";
import { JSDOM, VirtualConsole } from "jsdom";
import { waits } from "./poll.js";

register("./fresh.js", import.meta.url);

const HERE = path.dirname(fileURLToPath(import.meta.url));
const SERVER = process.env.OBEYA_BASE_URL.replace(/\/$/, "");
const BASE = "/f/acme-web";
const PAGE = pathToFileURL(path.join(HERE, "..", "..", "crates", "obeya", "assets", "obeya-page.js")).href;
const fetchHere = globalThis.fetch;
let pages = 0;

/** The globals a browser gives the page's modules, from window `w`. */
function globalsOf(w, fetch) {
  const names = ["window", "document", "HTMLElement", "Element", "Node", "customElements", "CustomEvent", "Event", "getComputedStyle",
    "MutationObserver", "requestAnimationFrame", "cancelAnimationFrame"];
  for (const n of names) Object.defineProperty(globalThis, n, { value: n === "window" ? w : w[n], configurable: true, writable: true });
  Object.defineProperty(globalThis, "fetch", { value: fetch, configurable: true, writable: true });
}

export const name = "built";

/** A page at a route ("/", "/t/431?view=ticket") of a fresh fixture world. */
export async function load(route = "/") {
  const reset = await fetchHere(SERVER + "/fixture/reset", { method: "POST", headers: { origin: SERVER } });
  if (!reset.ok) throw new Error("the fixture would not reset: " + reset.status);
  const errors = [];
  const copied = [];
  const vc = new VirtualConsole();
  vc.on("jsdomError", (e) => errors.push(e.message));
  let dom = null, page = null;
  // What the page has asked and heard, for p.quiet: the calls still out,
  // and when the last call came back or the live stream last said something.
  let out = 0, heard = Date.now();
  const get = async (url, init = {}) => {
    const live = /x-ndjson/.test(String((init.headers || {}).accept || ""));
    if (!live) out++;
    try {
      const r = await fetchHere(new URL(url, SERVER), { ...init, headers: { ...(init.headers || {}), origin: SERVER } });
      if (!live || !r.body) {
        await r.clone().arrayBuffer().catch(() => {});
        return r;
      }
      const told = new TransformStream({ transform(chunk, c) { heard = Date.now(); c.enqueue(chunk); } });
      return new Response(r.body.pipeThrough(told), { status: r.status, statusText: r.statusText, headers: r.headers });
    } finally {
      if (!live) { out--; heard = Date.now(); }
    }
  };
  // A closed page defines no more elements: a part it was still loading
  // lands after it closed.
  const shut = (w) => { w.customElements.define = () => {}; w.close(); };
  const boot = async (url) => {
    if (page) page.stop();
    if (dom) shut(dom.window);
    const html = await (await get(url)).text();
    dom = new JSDOM(html, {
      pretendToBeVisual: true,
      url,
      virtualConsole: vc,
      beforeParse(w) {
        w.HTMLDialogElement.prototype.showModal = function () { this.open = true; };
        w.HTMLDialogElement.prototype.close = function () { this.open = false; this.dispatchEvent(new w.Event("close")); };
        w.matchMedia = () => ({ matches: false, addEventListener() {} });
        w.Element.prototype.scrollIntoView = function () {};
        w.Element.prototype.animate = function () { const a = { onfinish: null }; setTimeout(() => a.onfinish && a.onfinish(), 10); return a; };
        w.document.execCommand = (cmd) => {
          const f = w.document.querySelector("textarea.obeya-copy-field[readonly]");
          if (cmd === "copy" && f) copied.push(f.value);
          return cmd === "copy";
        };
      },
    });
    const w = dom.window;
    w.addEventListener("error", (e) => errors.push(e.message));
    globalsOf(w, get);
    const { ObeyaPage } = await import(PAGE + "?obeya-page=" + ++pages);
    page = ObeyaPage.start({ window: w, document: w.document, fetch: get });
  };
  await boot(SERVER + BASE + route);

  const p = {
    get w() { return dom.window; },
    get d() { return dom.window.document; },
    get heard() { return out ? Date.now() : heard; },
    errors,
    copied,
    wait: (ms) => new Promise((r) => setTimeout(r, ms)),
    all: (sel) => [...p.d.querySelectorAll(sel)],
    byText: (sel, text) => p.all(sel).find((e) => e.textContent.includes(text)),
    async say(text) {
      await p.quiet();
      p.d.getElementById("obeya-box").value = text;
      p.d.getElementById("obeya-compose").dispatchEvent(new p.w.Event("submit", { cancelable: true }));
    },
    type(text) {
      const b = p.d.getElementById("obeya-box");
      b.value = text; b.setSelectionRange(text.length, text.length);
      b.dispatchEvent(new p.w.Event("input"));
    },
    route() {
      const l = p.w.location, at = l.pathname.startsWith(BASE) ? l.pathname.slice(BASE.length) : l.pathname;
      return (at || "/") + l.search + l.hash;
    },
    async goto(r) { await boot(SERVER + BASE + r); await p.drawn(); },
    async reload() { await boot(p.w.location.href); await p.drawn(); },
    back() { p.w.history.back(); },
    forward() { p.w.history.forward(); },
    close() { if (page) page.stop(); shut(dom.window); },
  };
  Object.assign(p, waits(p));
  return p;
}
