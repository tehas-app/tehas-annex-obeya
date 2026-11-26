// The built driver: Obeya in fixture mode at OBEYA_BASE_URL (the spec,
// section 13). Each page is the server's own shell for the address, in
// jsdom with its scripts not run; the page's modules are imported here in
// Node, as they are served, and started against that document with a fetch
// that resolves the page's paths against the server and says where a press
// comes from, as a browser would.
// Each page gets a fresh copy of the page's modules on its own window's
// globals (page.js), as the tehas kit's Solid needs.

import { JSDOM, VirtualConsole } from "jsdom";
import { waits } from "./poll.js";
import { fetchHere, pageFor, shut } from "./page.js";
import { REACH } from "./product.js";

const SERVER = process.env.OBEYA_BASE_URL.replace(/\/$/, "");
const BASE = "/f/acme-web";

export const name = "built";

/**
 * A fresh fixture world; with `sample` "first-sign-in", of a person not yet
 * offered the tour; with "no-releases", of a factory that plans no
 * releases; with "presses-unread", of a board answer that leaves the
 * release presses out (D24); with "rolling", of a factory whose releases roll on their own,
 * and with "rolled", one whose patch was prepared on its own; with
 * "plugin", of a factory whose plugin shapes the chat and adds the phase
 * #457 is in (D28); with "blueprint",
 * of #443's drafted blueprint whose question waits, and with
 * "blueprint-stale", the same with a reply not acted on for long (D16);
 * with "debug", of an installation with the debug output on, and with
 * "debug-nofile", the same for someone who may not file it (D17); with
 * "labels-only", of a factory kept by labels alone, with no press on a
 * ticket and no releases (D25); with "search-unread", of a search of the
 * person's chats that cannot be read; with "changes-unread", of #424,
 * whose pull requests industry could not read; with "left-out", of answers
 * that leave #455 and #456 out, #444 unread and #424's pull requests read
 * in part (OB-66); with "stream-lost", of industry's stream out of reach
 * for REACH.out (OB-68); with "board-refused", of releases refused with
 * the board beside the error, which is never read as a board (OB-107).
 * @param {string} [sample]
 */
async function fresh(sample) {
  const body = sample === "no-releases" ? JSON.stringify({ releases: "none" })
    : sample === "first-sign-in" ? JSON.stringify({ person: "first-sign-in" })
    : sample === "presses-unread" ? JSON.stringify({ presses: "unread" })
    : sample === "rolling" ? JSON.stringify({ roll: "prepare" })
    : sample === "rolled" ? JSON.stringify({ roll: "prepared" })
    : sample === "plugin" ? JSON.stringify({ skills: "plugin" })
    : sample === "blueprint" ? JSON.stringify({ blueprint: "on" })
    : sample === "blueprint-stale" ? JSON.stringify({ blueprint: "stale" })
    : sample === "debug" ? JSON.stringify({ experimental: "on" })
    : sample === "debug-nofile" ? JSON.stringify({ experimental: "on", report: "none" })
    : sample === "labels-only" ? JSON.stringify({ kept: "labels" })
    : sample === "search-unread" ? JSON.stringify({ search: "unread" })
    : sample === "changes-unread" ? JSON.stringify({ changes: "unread" })
    : sample === "left-out" ? JSON.stringify({ tickets: "left-out" })
    : sample === "stream-lost" ? JSON.stringify({ lost: REACH.out })
    : sample === "board-refused" ? JSON.stringify({ board: "refused" }) : undefined;
  const reset = await fetchHere(SERVER + "/fixture/reset", { method: "POST", headers: { origin: SERVER }, body });
  if (!reset.ok) throw new Error("the fixture would not reset: " + reset.status);
}

/** A page at a route ("/", "/t/431?view=ticket") of a fresh fixture world. */
export async function load(route = "/") {
  await fresh();
  const errors = [];
  const copied = [];
  const vc = new VirtualConsole();
  vc.on("jsdomError", (e) => errors.push(e.message));
  let dom = null, page = null;
  // What the page has asked and heard, for p.quiet: the calls still out,
  // and when the last call came back or the live stream last said something.
  let out = 0, heard = Date.now();
  const get = async (url, init = {}) => {
    // The live stream is known by its address, so a change of its framing
    // does not count it as a call still out; the accept test is the fallback.
    const at = new URL(url, SERVER);
    const live = at.pathname.endsWith("/live") || /x-ndjson/.test(String((init.headers || {}).accept || ""));
    if (!live) out++;
    try {
      const r = await fetchHere(at, { ...init, headers: { ...(init.headers || {}), origin: SERVER } });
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
    const w = dom.window;
    w.addEventListener("error", (e) => errors.push(e.message));
    const ObeyaPage = await pageFor(w, get);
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
    async goto(r, sample) { if (sample) await fresh(sample); await boot(SERVER + BASE + r); await p.drawn(); },
    async reload() { await boot(p.w.location.href); await p.drawn(); },
    back() { p.w.history.back(); },
    forward() { p.w.history.forward(); },
    close() { if (page) page.stop(); shut(dom.window); },
  };
  Object.assign(p, waits(p));
  return p;
}
