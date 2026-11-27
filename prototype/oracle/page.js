// The built page's modules in Node, for driver-built.js and signin-built.js.
// The islands are drawn by the tehas kit's Solid, which works on the
// globals a browser has (document, window, HTMLElement, customElements,
// fetch) and keeps state per page in its modules. So each page sets the
// globals to its own jsdom window and imports the page's modules afresh
// (fresh.js), as a browser loads them once per page.

import path from "node:path";
import { register } from "node:module";
import { fileURLToPath, pathToFileURL } from "node:url";

register("./fresh.js", import.meta.url);

const HERE = path.dirname(fileURLToPath(import.meta.url));
const PAGE = pathToFileURL(path.join(HERE, "..", "..", "crates", "obeya", "assets", "obeya-page.js")).href;
const NAMES = ["window", "document", "HTMLElement", "Element", "Node", "customElements", "CustomEvent", "Event", "getComputedStyle",
  "MutationObserver", "ResizeObserver", "requestAnimationFrame", "cancelAnimationFrame"];
let pages = 0;

/** Node's own fetch, for the harness's calls. */
export const fetchHere = globalThis.fetch;

/**
 * ObeyaPage of a fresh copy of the page's modules, on window `w`'s globals,
 * with `fetch` as the page's.
 * @param {any} w @param {typeof fetch} fetch
 */
export async function pageFor(w, fetch) {
  for (const n of NAMES) Object.defineProperty(globalThis, n, { value: n === "window" ? w : w[n], configurable: true, writable: true });
  Object.defineProperty(globalThis, "fetch", { value: fetch, configurable: true, writable: true });
  return (await import(PAGE + "?obeya-page=" + ++pages)).ObeyaPage;
}

/** Closes a page's window; a part it was still loading defines nothing once it lands. @param {any} w */
export function shut(w) {
  w.customElements.define = () => {};
  w.close();
}

/** Stops the last page and shuts its window, as the built copies do before each boot.
 * @param {{ stop(): void } | null} page @param {{ window: any } | null} dom */
export function tearDown(page, dom) {
  if (page) page.stop();
  if (dom) shut(dom.window);
}
