// What both built-harness copies share to stand the page up in jsdom (D8):
// the browser stand-ins jsdom lacks, the one list that gathers jsdom's and
// the window's errors, and the stop-and-shut of the last page.

import { VirtualConsole } from "jsdom";
import { shut } from "./page.js";

/**
 * The stand-ins for what a browser has and jsdom has not. The driver's copy
 * takes a `copied` list for the page's copy presses to write into; the
 * sign-in's copy has none and sees no difference.
 * @param {any} w @param {{ copied?: string[] }} [o]
 */
export const standIns = (w, o = {}) => {
  w.HTMLDialogElement.prototype.showModal = function () { this.open = true; };
  w.HTMLDialogElement.prototype.close = function () { this.open = false; this.dispatchEvent(new w.Event("close")); };
  w.matchMedia = () => ({ matches: false, addEventListener() {} });
  w.Element.prototype.scrollIntoView = function () {};
  // No layout here, so nothing to observe.
  w.ResizeObserver = class { observe() {} unobserve() {} disconnect() {} };
  w.Element.prototype.animate = function () { const a = { onfinish: null, cancel() {} }; setTimeout(() => a.onfinish && a.onfinish(), 10); return a; };
  w.document.execCommand = (cmd) => {
    const f = w.document.querySelector("textarea.obeya-copy-field[readonly]");
    if (cmd === "copy" && f && o.copied) o.copied.push(f.value);
    return cmd === "copy";
  };
};

/**
 * The error report: `vc` for JSDOM, `watch` for the window's own errors,
 * and the one list both append to.
 * @returns {{ errors: string[], vc: VirtualConsole, watch: (w: any) => void }}
 */
export const reporter = () => {
  const errors = [];
  const vc = new VirtualConsole();
  vc.on("jsdomError", (e) => errors.push(e.message));
  return { errors, vc, watch: (w) => w.addEventListener("error", (e) => errors.push(e.message)) };
};

/** Stop the last page and shut its window, as both copies do before a boot.
 * @param {{ stop(): void } | null} page @param {{ window: any } | null} dom */
export const tearDown = (page, dom) => {
  if (page) page.stop();
  if (dom) shut(dom.window);
};
