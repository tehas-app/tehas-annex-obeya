// The tickets news in its order (obeya-page.js, rowNews): the open
// ticket's row and whether the releases could be read are taken before the
// news lands and again after it, so the note knows both sides (OB-115). The
// page module defines its first islands when it loads, so bare stand-ins
// for the document and the custom elements take their place.
import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.document = /** @type {any} */ ({ createTreeWalker: () => ({}), createElement: () => ({ content: { textContent: "" }, innerHTML: "" }) });
globalThis.HTMLElement = /** @type {any} */ (class {});
globalThis.customElements = /** @type {any} */ ({ define() {}, get() {} });

const { rowNews } = await import("../obeya-page.js");
const { land, tickets } = await import("../obeya-data.render.js");

/** The feed as the page puts it: written, then landed. @param {any} v */
const put = (v) => { tickets().put(v); land(); };

const row = (/** @type {any} */ x) => /** @type {any} */ ({ n: 455, stage: "build", release: "current", hold: null, ...x });

test("rowNews: the row and the releases' state before the news, then after it", async () => {
  put({ tickets: [row({ release: null })], places_unread: true });
  /** @type {unknown[][]} */
  const told = [];
  await rowNews(455, () => { put({ tickets: [row({})], places_unread: false }); }, (...a) => { told.push(a); });
  assert.deepEqual(told, [[455, row({ release: null }), row({}), "row", true, false]]);
});

test("rowNews: news that waits for its read is told once it has landed", async () => {
  put({ tickets: [row({})], places_unread: false });
  /** @type {unknown[][]} */
  const told = [];
  const lands = () => new Promise((r) => setTimeout(() => { put({ tickets: [row({ release: "next" })], places_unread: false }); r(undefined); }));
  await rowNews(455, lands, (...a) => { told.push(a); });
  assert.deepEqual(told, [[455, row({}), row({ release: "next" }), "row", false, false]]);
});

test("rowNews: with no ticket open the news lands and nothing is told", async () => {
  put({ tickets: [row({})], places_unread: true });
  let landed = false;
  await rowNews(null, () => { landed = true; }, () => assert.fail("told"));
  assert.equal(landed, true);
});
