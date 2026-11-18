// The built driver: Obeya in fixture mode at OBEYA_BASE_URL (the spec,
// section 13). Each page is the server's own shell for the address, in
// jsdom with its scripts not run; the page's modules are imported here in
// Node, as they are served, and started against that document with a fetch
// that resolves the page's paths against the server and says where a press
// comes from, as a browser would.

import path from "node:path";
import { fileURLToPath } from "node:url";
import { JSDOM, VirtualConsole } from "jsdom";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const SERVER = process.env.OBEYA_BASE_URL.replace(/\/$/, "");
const BASE = "/f/acme-web";
const { ObeyaPage } = await import(path.join(HERE, "..", "..", "crates", "obeya", "assets", "obeya-page.js"));

export const name = "built";

/** A page at a route ("/", "/t/431?view=ticket") of a fresh fixture world. */
export async function load(route = "/") {
  const reset = await fetch(SERVER + "/fixture/reset", { method: "POST", headers: { origin: SERVER } });
  if (!reset.ok) throw new Error("the fixture would not reset: " + reset.status);
  const errors = [];
  const copied = [];
  const vc = new VirtualConsole();
  vc.on("jsdomError", (e) => errors.push(e.message));
  let dom = null, page = null;
  const get = (url, init = {}) => fetch(new URL(url, SERVER), { ...init, headers: { ...(init.headers || {}), origin: SERVER } });
  const boot = async (url) => {
    if (page) page.stop();
    if (dom) dom.window.close();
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
    page = ObeyaPage.start({ window: w, document: w.document, fetch: get });
  };
  await boot(SERVER + BASE + route);

  const p = {
    get w() { return dom.window; },
    get d() { return dom.window.document; },
    errors,
    copied,
    wait: (ms) => new Promise((r) => setTimeout(r, ms)),
    all: (sel) => [...p.d.querySelectorAll(sel)],
    byText: (sel, text) => p.all(sel).find((e) => e.textContent.includes(text)),
    say(text) {
      p.d.getElementById("obeya-box").value = text;
      p.d.getElementById("obeya-compose").dispatchEvent(new p.w.Event("submit", { cancelable: true }));
    },
    type(text) {
      const b = p.d.getElementById("obeya-box");
      b.value = text; b.setSelectionRange(text.length, text.length);
      b.dispatchEvent(new p.w.Event("input"));
    },
    async search(word) {
      const q = p.d.getElementById("obeya-q");
      q.value = word; q.dispatchEvent(new p.w.Event("input"));
      await p.wait(450);
      return p.all("#obeya-results .obeya-hit");
    },
    route() {
      const l = p.w.location, at = l.pathname.startsWith(BASE) ? l.pathname.slice(BASE.length) : l.pathname;
      return (at || "/") + l.search + l.hash;
    },
    goto(r) { return boot(SERVER + BASE + r); },
    reload() { return boot(p.w.location.href); },
    back() { p.w.history.back(); },
    forward() { p.w.history.forward(); },
    close() { if (page) page.stop(); dom.window.close(); },
  };
  return p;
}
