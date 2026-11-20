// The prototype driver: ../index.html in jsdom, its script run as a browser
// would. Each page starts at a route, as the page's address names it
// (see "Addresses" in index.html): the route goes after "#", since the
// prototype is one static file.

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { JSDOM, VirtualConsole } from "jsdom";
import { waits } from "./poll.js";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const PAGE = fs.readFileSync(path.join(HERE, "..", "index.html"), "utf8");
// Plain http, as the workshop is served on the tailnet, so copying takes the
// selected field's path rather than the clipboard API.
const BASE = "http://192.168.42.155:8765/";

export const name = "prototype";

/**
 * One page, at a route ("/", "/t/431?view=ticket"). A reload or a new route
 * makes a fresh document; `p.d` and `p.w` always name the one in view.
 * The browser features jsdom lacks are stood in for: <dialog>, matchMedia,
 * scrolling, ResizeObserver, the Web Animations API, and copying, which
 * records what was copied.
 */
export async function load(route = "/") {
  const errors = [];
  const copied = [];
  const vc = new VirtualConsole();
  vc.on("jsdomError", (e) => errors.push(e.message));
  let dom = null;
  const boot = (url) => {
    if (dom) dom.window.close();
    dom = new JSDOM(PAGE, {
      runScripts: "dangerously",
      pretendToBeVisual: true,
      url,
      virtualConsole: vc,
      beforeParse(w) {
        w.HTMLDialogElement.prototype.showModal = function () { this.open = true; };
        w.HTMLDialogElement.prototype.close = function () { this.open = false; this.dispatchEvent(new w.Event("close")); };
        w.matchMedia = () => ({ matches: false, addEventListener() {} });
        w.Element.prototype.scrollIntoView = function () {};
        // No layout here, so nothing to observe.
        w.ResizeObserver = class { observe() {} unobserve() {} disconnect() {} };
        w.Element.prototype.animate = function () { const a = { onfinish: null, cancel() {} }; setTimeout(() => a.onfinish && a.onfinish(), 10); return a; };
        w.document.execCommand = (cmd) => {
          const f = w.document.querySelector("textarea.obeya-copy-field[readonly]");
          if (cmd === "copy" && f) copied.push(f.value);
          return cmd === "copy";
        };
      },
    });
  };
  boot(BASE + "#" + route);

  const p = {
    get w() { return dom.window; },
    get d() { return dom.window.document; },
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
    // The route the address names now, in the built page's form.
    route() { const h = p.w.location.hash; return h.startsWith("#/") ? h.slice(1) : "/"; },
    goto(r, sample) { boot(BASE + (sample ? "?sample=" + sample : "") + "#" + r); return p.drawn(); },
    reload() { boot(p.w.location.href); return p.drawn(); },
    back() { p.w.history.back(); },
    forward() { p.w.history.forward(); },
    close() { dom.window.close(); },
  };
  Object.assign(p, waits(p));
  return p;
}
