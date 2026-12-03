// The built Obeya in a real browser: the fixture opened by every view's
// address at a phone's 390 px and at 1280 px, in headless Chromium through
// playwright-core. The scenarios run in jsdom; this catches what jsdom does
// not draw: console errors, CSP violations, failed requests, a sideways
// page scroll, focus through the top bar, a reload that loses the view,
// and back and forward.
//
// Every step waits for the state it is about to read or press, never for a
// fixed time, as the scenarios do (poll.js): the page is drawn, its calls
// are answered, its animations have ended, or the state a check reads has
// come. A busy machine stretches the page's clock, so a fixed wait races it.
// The waits on time are the board's hold, whose deadline is the prototype's
// HOLD, which the built board's must match (product.js). Each part runs on
// its own: one that throws, a Playwright timeout among them, fails by its
// name and the run goes on.
//
// Run: npm run test:browser. The browser is OBEYA_BROWSER (a path) when it
// is set, else playwright's own Chromium if it is installed
// (npx playwright@1.49.1 install chromium). With neither, or with no
// playwright-core, or when playwright's own will not start, the run says
// SKIPPED and exits 0; an OBEYA_BROWSER that is missing, not executable
// or will not start fails.
// OBEYA_SHOTS names a folder for a screenshot of each view. OBEYA_BIN names
// a binary to use instead of building one. Exits 1 on any failure.

import fs from "node:fs";
import path from "node:path";
import { DEADLINE, QUIET, untilAsync } from "./poll.js";
import { HOLD } from "./product.js";
import { startFixture } from "./serve-built.js";

// The logotype's shape, from the vendored file the built page serves.
const LOGOTYPE_RATIO = (() => {
  const svg = fs.readFileSync(new URL("../../vendor/tehas/host/fun/tehas-logotype.svg", import.meta.url), "utf8");
  const [, , w, h] = (/viewBox="([^"]+)"/.exec(svg) || [, "0 0 1 1"])[1].split(/\s+/).map(Number);
  return w / h;
})();


const skip = (why) => { console.log("SKIPPED the browser check: " + why); process.exit(0); };

/** @type {any} */
let chromium;
try { ({ chromium } = await import("playwright-core")); } catch (_) { skip("playwright-core is not installed"); }
const exe = process.env.OBEYA_BROWSER || chromium.executablePath();
// The test -x shape: a file that is there but not runnable is no browser.
const runnable = (p) => {
  if (!p || !fs.existsSync(p)) return false;
  try { fs.accessSync(p, fs.constants.X_OK); return true; } catch (_) { return false; }
};
if (!runnable(exe)) {
  // A browser named on purpose must run: a missing or unrunnable one
  // fails the way a dead one does, naming the path it was given.
  if (process.env.OBEYA_BROWSER) { console.log("FAIL the browser named in OBEYA_BROWSER is not an executable file at " + exe); process.exit(1); }
  skip("no Chromium at " + (exe || "playwright's path") + "; set OBEYA_BROWSER or install one");
}
let browser;
try { browser = await chromium.launch({ executablePath: exe }); } catch (e) {
  const why = "the browser would not start: " + String(e.message).split("\n")[0];
  // A browser named on purpose must run; one merely found may be skipped.
  if (process.env.OBEYA_BROWSER) { console.log("FAIL " + why); process.exit(1); }
  skip(why);
}

const shots = process.env.OBEYA_SHOTS || "";
if (shots) fs.mkdirSync(shots, { recursive: true });
const server = await startFixture();
const base = server + "/f/acme-web";
const fails = [];
const check = (what, ok) => { console.log((ok ? "ok   " : "FAIL ") + what); if (!ok) fails.push(what); };
/** For a stand-in server that is slow on purpose, never for a check. */
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
/** What an error says, on one line. @param {any} e */
const said = (e) => (e && e.name ? e.name + ": " : "") + String(e && e.message || e).split("\n")[0];
// A step no one waited for that fails later fails the run by that, never
// ends it unseen.
process.on("unhandledRejection", (e) => check("a step not waited for threw (" + said(e) + ")", false));

/** Lets a Playwright wait that ran out of time pass, so the check after it fails as it would; anything else is thrown on. @param {any} e */
const timedOut = (e) => { if (!e || e.name !== "TimeoutError") throw e; };

/**
 * Calls `get` until `ok` says yes of what it gave, and resolves with that,
 * or with what it gave last at the deadline, so the check that reads it
 * fails as it would have. A `get` that throws, as an evaluate on a page
 * between two documents does, counts as not yet.
 * @template T
 * @param {() => Promise<T>} get @param {(v: T) => boolean} [ok] @param {number} [ms]
 * @returns {Promise<T>}
 */
async function till(get, ok = (v) => !!v, ms = DEADLINE) {
  /** @type {any} */
  let v;
  await untilAsync(async () => ok(v = await get()), ms);
  return v;
}

/** Once the browser has drawn two frames: what was just asked is on the screen. @param {any} p */
const frame = (p) => p.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(() => r(true)))));

/**
 * Once no animation that ends is still running (a fold, a fade, a
 * transition), then two frames. Spinners and wiggles run for ever and are
 * not waited for.
 * @param {any} p
 */
const still = (p) => p.evaluate(async () => {
  for (let i = 0; i < 20; i++) {
    const going = document.getAnimations().filter((a) => a.playState === "running" && Number.isFinite(Number(a.effect?.getComputedTiming().endTime)));
    if (!going.length) break;
    await Promise.all(going.map((a) => a.finished.catch(() => {})));
  }
  await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
});

/**
 * Once the page's own clock has run HOLD from now, then a frame. The
 * board's hold timer was set at the press, before this one and as long, so
 * it has fired by then however slow the machine: for a check that a hold
 * did not lift.
 * @param {any} p
 */
const pastHold = (p) => p.evaluate((ms) => new Promise((r) => setTimeout(() => requestAnimationFrame(() => r(true)), ms)), HOLD);

/** The browser contexts the running part opened, closed when it ends. @type {any[]} */
const contexts = [];

/**
 * Runs one part of the check. One that throws, a Playwright timeout among
 * them, fails by its name, and the next part runs.
 * @param {string} name @param {() => Promise<void>} run
 */
async function part(name, run) {
  try { await run(); } catch (e) { check(`${name}: did not finish (${said(e)})`, false); }
  finally { for (const c of contexts.splice(0)) await c.close().catch(() => {}); }
}

/**
 * Presses `text` in the row at `row`: the press itself when it is in sight,
 * else its stand-in in the row's More actions, as a person would.
 * @param {any} p @param {string} row @param {string} text
 */
async function pressIn(p, row, text) {
  const real = p.locator(row + " > button:not(.obeya-over)", { hasText: text });
  if (await real.count()) return real.first().click();
  await p.locator(row + " > .obeya-more > button.obeya-more-btn").click();
  await p.locator(row + " > .obeya-more .obeya-more-item", { hasText: text }).click();
}

/**
 * A fresh fixture world and a page that records what goes wrong, with
 * `settle`, which resolves once the page is drawn and has nothing out.
 * @param {{ width: number, height: number }} vp @param {{ touch?: boolean }} [o] touch: a phone's touch screen
 */
async function open(vp, o = {}) {
  const reset = await fetch(server + "/fixture/reset", { method: "POST", headers: { origin: server } });
  if (!reset.ok) throw new Error("the fixture would not reset: " + reset.status);
  const ctx = await browser.newContext(o.touch ? { viewport: vp, hasTouch: true, isMobile: true, deviceScaleFactor: 2 } : { viewport: vp });
  contexts.push(ctx);
  const p = await ctx.newPage();
  /** @type {string[]} */
  const wrong = [];
  await p.addInitScript(() => {
    /** @type {any} */ (window).__csp = [];
    document.addEventListener("securitypolicyviolation", (e) => /** @type {any} */ (window).__csp.push(e.violatedDirective + " " + e.blockedURI));
  });
  p.on("console", (m) => { if (m.type() === "error") wrong.push("console: " + m.text()); });
  p.on("pageerror", (e) => wrong.push("error: " + e.message));
  p.on("requestfailed", (r) => { if (!/ERR_ABORTED/.test(r.failure()?.errorText || "")) wrong.push("failed: " + r.url()); });
  p.on("response", (r) => { if (r.status() >= 400) wrong.push("http " + r.status() + " " + r.url()); });
  // The calls still out, and when the last one ended. The live stream stays
  // open for good, so it is not one.
  const out = new Set();
  let ended = Date.now();
  const live = (/** @type {any} */ r) => new URL(r.url()).pathname.endsWith("/live");
  p.on("request", (r) => { if (!live(r)) out.add(r); });
  const done = (/** @type {any} */ r) => { if (out.delete(r)) ended = Date.now(); };
  p.on("requestfinished", done);
  p.on("requestfailed", done);
  /** Once the page has had no call out for a moment. */
  const quiet = () => untilAsync(async () => out.size === 0 && Date.now() - ended >= QUIET);
  /**
   * Once the page is loaded and drawn: every island it has defined is
   * mounted, nothing shows as loading, its calls are answered and its
   * animations have ended.
   */
  const settle = async () => {
    await p.waitForLoadState("load", { timeout: DEADLINE }).catch(timedOut);
    await till(() => p.evaluate(() => document.body.getAttribute("aria-busy") !== "true"
      && !document.querySelector('.obeya-skel-wrap, dialog[open][aria-busy="true"]')
      && [...document.querySelectorAll("*")].every((e) => !e.localName.startsWith("obeya-") || e.localName === "obeya-toast"
        || !customElements.get(e.localName) || e.hasAttribute("data-tehas-mounted"))));
    await quiet();
    await still(p);
  };
  return { ctx, p, wrong, settle, quiet };
}

/** What the screen shows, to compare across a reload. */
const shown = (p) => p.evaluate(() => JSON.stringify({
  open: [...document.querySelectorAll("dialog[open]")].map((d) => d.id + ":" + (d.querySelector("h1, h2, h3")?.textContent || "").trim()),
  topic: (document.querySelector("#obeya-topic")?.textContent || "").replace(/\s+/g, " ").trim(),
  q: /** @type {HTMLInputElement | null} */ (document.querySelector("#obeya-q"))?.value || "",
}));

/** Elements past the right edge that nothing clips. @param {number} w */
const past = (p, w) => p.evaluate((w) => {
  const out = [];
  if (document.documentElement.scrollWidth > w) out.push("the page is " + document.documentElement.scrollWidth + " px wide");
  for (const e of document.querySelectorAll("body *")) {
    const b = e.getBoundingClientRect();
    if (!b.width || !b.height || b.right <= w + 1) continue;
    let clipped = false;
    for (let a = e.parentElement; a && a !== document.body; a = a.parentElement) {
      if (getComputedStyle(a).overflowX !== "visible" && a.getBoundingClientRect().right <= w + 1) { clipped = true; break; }
    }
    if (!clipped) out.push(e.tagName.toLowerCase() + (e.id ? "#" + e.id : "") + " ends at " + Math.round(b.right));
  }
  return out.slice(0, 4);
}, w);

/** How many elements match `sel` now. @param {any} p @param {string} sel */
const count = (p, sel) => p.locator(sel).count();

// #482: each entry declares what it is. The bar-fit checks read the kind,
// so a future desktop entry below any width still runs them with teeth.
const VIEWPORTS = [{ name: "phone", kind: "phone", width: 390, height: 844 }, { name: "wide", kind: "desktop", width: 1280, height: 800 }];
const CID = "sb9x4tk3q"; // the fixture's "Search box for tickets"
const ROUTES = [
  ["new chat", "/"], ["a chat", "/c/" + CID], ["a ticket's chat", "/t/431"], ["the ticket view", "/t/431?view=ticket"],
  ["Milestones", "/?view=milestones"], ["Commands", "/?view=commands"],
  ...["chats", "recent", "needs", "tasks"].map((k) => ["the list of " + k, "/?list=" + k]),
  ["a stage's list", "/?list=stage&stage=build"], ["a release's list", "/?list=release&release=current"],
  ["search's list", "/?q=wizard&list=search&in=tickets"], ["search", "/?q=wizard"], ["a message", "/c/" + CID + "#m-3"],
];

for (const vp of VIEWPORTS) {
  for (const [name, route] of ROUTES) await part(`${vp.name}, ${name}`, async () => {
    const { p, wrong, settle } = await open(vp);
    await p.goto(base + route); await settle();
    if (shots) await p.screenshot({ path: path.join(shots, vp.name + "-" + name.replace(/\W+/g, "-") + ".png") });
    const csp = await p.evaluate(() => /** @type {any} */ (window).__csp);
    check(`${vp.name}, ${name}: no CSP violation ${csp.join("; ")}`, !csp.length);
    check(`${vp.name}, ${name}: no error or failed request ${wrong.join("; ")}`, !wrong.length);
    const over = await past(p, vp.width);
    check(`${vp.name}, ${name}: nothing past the right edge ${over.join("; ")}`, !over.length);
    const before = await shown(p), at = p.url();
    await p.reload(); await settle();
    check(`${vp.name}, ${name}: a reload keeps the view`, p.url() === at && (await shown(p)) === before);
  });

  // A ticket's and an epic's actions: one row right under the box, on its
  // edges, above the hint: their name, a rule, then the presses beside it.
  for (const [what, route] of [["a ticket's", "/t/431"], ["an epic's", "/t/421"]]) await part(`${vp.name}: ${what} actions`, async () => {
    const { p, settle } = await open(vp);
    await p.goto(base + route); await settle();
    const at = await p.evaluate(() => {
      const r = document.getElementById("obeya-presses"), b = document.querySelector(".obeya-box"), h = document.querySelector(".obeya-hint");
      const name = document.querySelector(".obeya-acts-panel > .obeya-acts-h");
      if (!r || !b || !name || r.hidden) return null;
      const rb = r.getBoundingClientRect(), bb = b.getBoundingClientRect(), nb = name.getBoundingClientRect();
      const hint = h && getComputedStyle(h).display !== "none" ? h.getBoundingClientRect().top : null;
      // On a narrow screen the presses may wrap onto a line of their own, under the name.
      const under = rb.top >= nb.bottom - 1 && Math.abs(rb.left - bb.left) <= 1;
      return { gap: Math.min(rb.top, nb.top) - bb.bottom, left: nb.left - bb.left, right: bb.right - rb.right, beside: under ? "under" : Math.round(rb.left - nb.right),
        rule: getComputedStyle(name).borderRightStyle, hint: hint == null ? null : hint - Math.max(rb.bottom, nb.bottom) };
    });
    check(`${vp.name}: ${what} actions sit right under the box, on its edges, named, the presses beside their name (${JSON.stringify(at)})`,
      !!at && at.gap >= 0 && at.gap <= 16 && Math.abs(at.left) <= 1 && at.right >= -1 && (at.beside > 0 || (vp.width < 700 && at.beside === "under")) && at.rule === "solid" && (at.hint == null || at.hint >= 0));
  });

  // The ticket view: its progress and presses are one block between its
  // head and its text, which never scrolls while the text does.
  await part(`${vp.name}: the ticket view's block`, async () => {
    const { p, settle } = await open({ width: vp.width, height: Math.min(vp.height, 640) });
    await p.goto(base + "/t/427?view=ticket"); await settle();
    const where = () => p.evaluate(() => {
      const box = (/** @type {string} */ s) => { const e = document.querySelector("#obeya-sheet " + s); return e ? e.getBoundingClientRect() : null; };
      const head = box(".obeya-sheet-head"), pin = box(".obeya-sheet-pin"), body = box(".obeya-sheet-body");
      const b = /** @type {HTMLElement | null} */ (document.querySelector("#obeya-sheet .obeya-sheet-body"));
      const pe = /** @type {HTMLElement | null} */ (document.querySelector("#obeya-sheet .obeya-sheet-pin"));
      if (!head || !pin || !body || !b || !pe) return null;
      return { top: Math.round(pin.top), height: Math.round(pin.height), joined: Math.round(pin.top - head.bottom), under: Math.round(body.top - pin.bottom),
        scrolls: b.scrollHeight > b.clientHeight + 1, still: pe.scrollHeight <= pe.clientHeight + 1, scrolled: b.scrollTop };
    });
    const before = await where();
    await p.evaluate(() => { const b = /** @type {HTMLElement} */ (document.querySelector("#obeya-sheet .obeya-sheet-body")); b.scrollTop = b.scrollHeight; });
    await still(p);
    const after = await where();
    check(`${vp.name}: the ticket view's progress and presses sit between its head and its text, with no gap (${JSON.stringify(before)})`,
      !!before && before.height > 0 && Math.abs(before.joined) <= 1 && Math.abs(before.under) <= 1 && before.still);
    check(`${vp.name}: the text scrolls under them, and they stay put (${JSON.stringify(after)})`,
      !!before && !!after && before.scrolls && after.scrolled > 0 && after.top === before.top && after.height === before.height);
  });

  // Frozen work: Hold is off, and drawn so, beside a press that is on.
  await part(`${vp.name}: a frozen ticket's Hold`, async () => {
    const { p, settle } = await open(vp);
    await p.goto(base + "/t/440"); await settle();
    const look = await p.evaluate(() => {
      const bs = [...document.querySelectorAll("#obeya-presses > button.obeya-btn")];
      const hold = bs.find((b) => b.textContent.trim() === "Hold"), on = bs.find((b) => !(/** @type {HTMLButtonElement} */ (b)).disabled);
      if (!hold || !on) return null;
      const st = (/** @type {Element} */ b) => { const c = getComputedStyle(b); return { off: /** @type {HTMLButtonElement} */ (b).disabled, opacity: +c.opacity, cursor: c.cursor }; };
      return { hold: st(hold), on: st(on) };
    });
    check(`${vp.name}: a frozen ticket's Hold is greyed out, unlike its other presses (${JSON.stringify(look)})`,
      !!look && look.hold.off && look.hold.opacity < 0.6 && look.hold.cursor === "default" && look.on.opacity === 1 && look.on.cursor === "pointer");
  });

  // A primary press keeps its label readable on hover: light on green,
  // never the plain press's dark hover colour.
  await part(`${vp.name}: a hovered primary press`, async () => {
    const { p, settle } = await open(vp);
    await p.goto(base + "/t/431"); await settle();
    await pressIn(p, "#obeya-presses", "Hold");
    const go = p.locator("dialog#obeya-confirm[open] button.obeya-primary");
    await go.first().waitFor({ timeout: DEADLINE }).catch(timedOut);
    if (await go.count()) await go.first().hover();
    const good = (/** @type {any} */ look) => !!look && look.hovered && look.color === look.want;
    // The hover colour may fade in: read it once it has.
    const look = await till(() => p.evaluate(() => {
      const b = document.querySelector("dialog#obeya-confirm[open] button.obeya-primary");
      if (!b) return null;
      const probe = document.createElement("span");
      probe.style.color = "var(--text-on-good)";
      b.parentElement?.append(probe);
      const want = getComputedStyle(probe).color;
      probe.remove();
      return { hovered: b.matches(":hover"), color: getComputedStyle(b).color, want };
    }), good);
    check(`${vp.name}: a hovered primary press keeps its light label (${JSON.stringify(look)})`, good(look));
  });

  // The preview of a ticket ready to merge: the app drawn at 1440 by 900,
  // scaled to fit its dialog whole and centred, again when the window
  // changes. The preview's own address is answered here.
  await part(`${vp.name}: the preview`, async () => {
    const { p, settle } = await open(vp);
    await p.route(/^https:\/\/uat-454\.acme\.tehas\//, (r) => r.fulfill({ status: 200, contentType: "text/html", body: "<!doctype html><title>The preview</title><body style=\"margin:0;background:#cde\">Preview</body>" }));
    await p.goto(base + "/t/424"); await settle();
    await pressIn(p, "#obeya-presses", "Open preview");
    const fit = () => p.evaluate(() => {
      const st = document.querySelector("dialog.obeya-preview[open] .obeya-pv-stage"), f = document.querySelector("dialog.obeya-preview[open] iframe");
      if (!st || !f) return null;
      // The stage's inner box, inside its border, is what the frame fits.
      const o = st.getBoundingClientRect(), b = f.getBoundingClientRect(), d = /** @type {HTMLElement} */ (st.closest("dialog")).getBoundingClientRect();
      const s = { left: o.left + st.clientLeft, top: o.top + st.clientTop, width: st.clientWidth, height: st.clientHeight, right: o.left + st.clientLeft + st.clientWidth, bottom: o.top + st.clientTop + st.clientHeight };
      const k = Math.min(s.width / 1440, s.height / 900, 1);
      return { k: +k.toFixed(3), w: Math.round(b.width), h: Math.round(b.height), want: [Math.round(1440 * k), Math.round(900 * k)],
        inside: b.left >= s.left - 1 && b.right <= s.right + 1 && b.top >= s.top - 1 && b.bottom <= s.bottom + 1 && d.right <= innerWidth + 1 && d.bottom <= innerHeight + 1,
        centred: Math.abs((b.left - s.left) - (s.right - b.right)) <= 1.5 && Math.abs((b.top - s.top) - (s.bottom - b.bottom)) <= 1.5,
        fills: Math.abs(b.width - s.width) <= 1.5 || Math.abs(b.height - s.height) <= 1.5 };
    });
    const ok = (/** @type {any} */ x) => !!x && Math.abs(x.w - x.want[0]) <= 1 && Math.abs(x.h - x.want[1]) <= 1 && x.inside && x.centred && x.fills;
    const first = await till(fit, ok);
    check(`${vp.name}: the preview is drawn at 1440 by 900 and scaled to fit, centred (${JSON.stringify(first)})`, ok(first));
    if (vp.width < 700) {
      const box = await p.evaluate(() => { const d = document.querySelector("dialog.obeya-preview[open]"); if (!d) return null; const b = d.getBoundingClientRect(); return [b.left, b.top, b.width, b.height, innerWidth, innerHeight].map(Math.round); });
      check(`${vp.name}: the preview fills the screen (${JSON.stringify(box)})`, !!box && box[0] === 0 && box[1] === 0 && box[2] === box[4] && box[3] === box[5]);
    }
    const app = () => p.frames().find((f) => /uat-454/.test(f.url()));
    const title = await till(async () => { const f = app(); return f ? f.title() : ""; }, (t) => t === "The preview");
    check(`${vp.name}: the preview's app loads in it`, !!app() && title === "The preview");
    await p.setViewportSize({ width: Math.round(vp.width * 0.8), height: Math.round(vp.height * 0.7) });
    const again = (/** @type {any} */ x) => ok(x) && !!first && x.k !== first.k;
    const second = await till(fit, again);
    check(`${vp.name}: and fits again when the window changes (${JSON.stringify(second)})`, again(second));
    const csp = await p.evaluate(() => /** @type {any} */ (window).__csp);
    check(`${vp.name}: the preview breaks no CSP rule ${csp.join("; ")}`, !csp.length);
    await p.keyboard.press("Escape");
    check(`${vp.name}: Escape closes the preview`, (await till(() => count(p, "dialog.obeya-preview[open]"), (n) => n === 0)) === 0);
  });

  // The actions keep to one line; what does not fit is in More actions,
  // whose menu opens in sight. A ticket ready to merge shows its preview
  // whole at the foot of the logbook, where there is room for one.
  await part(`${vp.name}: the actions on one line`, async () => {
    const { p, settle } = await open(vp);
    await p.route(/^https:\/\/uat-454\.acme\.tehas\//, (r) => r.fulfill({ status: 200, contentType: "text/html", body: "<!doctype html><title>The preview</title><body style=\"margin:0;background:#cde\">Preview</body>" }));
    await p.goto(base + "/t/424"); await settle();
    const row = await p.evaluate(() => {
      const r = document.getElementById("obeya-presses");
      if (!r || r.hidden) return null;
      const shown = [...r.children].filter((k) => getComputedStyle(k).display !== "none").map((k) => k.getBoundingClientRect());
      const over = r.querySelectorAll(":scope > .obeya-over").length;
      return { shown: shown.length, over, lines: new Set(shown.map((b) => Math.round(b.top + b.height / 2))).size, right: Math.max(...shown.map((b) => b.right)) <= r.getBoundingClientRect().right + 1 };
    });
    check(`${vp.name}: the actions keep to one line (${JSON.stringify(row)})`, !!row && row.shown > 0 && row.lines === 1 && row.right);
    if (row && row.over) {
      await p.locator("#obeya-presses > .obeya-more > button.obeya-more-btn").click();
      const good = (/** @type {any} */ menu) => !!menu && menu.seen && menu.items === row.over;
      const menu = await till(() => p.evaluate(() => {
        const m = document.querySelector("#obeya-presses .obeya-more-menu");
        if (!m) return null;
        const b = m.getBoundingClientRect();
        return { items: m.querySelectorAll(".obeya-more-item, select").length, seen: b.width > 0 && b.left >= 0 && b.right <= innerWidth + 1 && b.top >= 0 && b.bottom <= innerHeight + 1 };
      }), good);
      check(`${vp.name}: More actions opens its menu in sight, a stand-in for each press left out (${JSON.stringify(menu)})`, good(menu));
      await p.keyboard.press("Escape");
      await till(() => p.evaluate(() => !(document.querySelector("#obeya-presses .obeya-more-menu")?.getBoundingClientRect().width)));
    }
    const log = await p.evaluate(() => {
      const l = document.getElementById("obeya-log");
      if (!l || getComputedStyle(l).display === "none") return { shown: false };
      const st = l.querySelector(".obeya-log-pv-stage"), f = st && st.querySelector("iframe");
      if (!st || !f) return { shown: true, stage: false };
      const o = st.getBoundingClientRect(), b = f.getBoundingClientRect(), lb = l.getBoundingClientRect();
      return { shown: true, stage: true, w: Math.round(b.width), h: Math.round(b.height), sw: st.clientWidth, sh: st.clientHeight,
        inside: b.left >= o.left - 1 && b.right <= o.right + 1 && b.top >= o.top - 1 && b.bottom <= o.bottom + 1 && o.bottom <= lb.bottom + 1 };
    });
    if (log.shown) check(`${vp.name}: the logbook's preview is the app scaled whole to its column (${JSON.stringify(log)})`,
      !!log.stage && !!log.inside && Math.abs(log.w - log.sw) <= 2 && Math.abs(log.h - Math.round(log.sw * 900 / 1440)) <= 2);
    const csp = await p.evaluate(() => /** @type {any} */ (window).__csp);
    check(`${vp.name}: the actions and the logbook's preview break no CSP rule ${csp.join("; ")}`, !csp.length);
  });

  // The top bar by keyboard: every stop visible, in the bar's order.
  await part(`${vp.name}: the top bar by keyboard`, async () => {
    const { p, settle } = await open(vp);
    await p.goto(base + "/"); await settle();
    const stops = [];
    for (let i = 0; i < 6; i++) {
      await p.keyboard.press("Tab");
      stops.push(await p.evaluate(() => {
        const e = /** @type {HTMLElement} */ (document.activeElement);
        return { label: e.getAttribute("aria-label") || e.textContent?.trim() || e.id, bar: !!e.closest(".topbar"), seen: e.getBoundingClientRect().width > 0 };
      }));
    }
    const want = vp.width < 700 ? /^Needs you.*\|Tasks.*\|Milestones.*\|Pinned chats.*\|Search\|Signed in as/ : /^Tasks.*\|Milestones.*\|Pinned chats.*\|Search your chats and tickets\|Signed in as/;
    const said = stops.filter((s) => s.bar).map((s) => s.label).join("|");
    check(`${vp.name}: Tab goes through the top bar in order (${said})`, want.test(said) && stops.every((s) => s.seen));
  });

  // The wordmark as the prototype draws it, 26 px tall and as wide as the
  // file's shape makes it; the first view fetches only its own modules, and
  // a part loaded later links its hashed stylesheet. The presses load once
  // the first view is drawn, so they are not counted here.
  await part(`${vp.name}: the wordmark and the first view's fetches`, async () => {
    const { p, settle } = await open(vp);
    /** @type {string[]} */
    const got = [];
    p.on("request", (r) => got.push(new URL(r.url()).pathname));
    await p.goto(base + "/"); await settle();
    if (vp.width >= 700) {
      const mark = await p.evaluate(() => { const b = /** @type {HTMLElement} */ (document.querySelector(".mark .obeya-wordmark")).getBoundingClientRect(); return [b.width, b.height]; });
      check(`${vp.name}: the wordmark is 26 px tall and keeps its shape (${mark.map(Math.round).join(" by ")})`, mark[1] === 26 && Math.abs(mark[0] - 26 * LOGOTYPE_RATIO) < 1);
    }
    const early = got.filter((u) => /obeya-(board|ticket|commands|list)\./.test(u));
    check(`${vp.name}: the first view fetches no part loaded later ${early.join(" ")}`, !early.length);
    // Every island that reads an address reads the one feed of the page.
    const asked = ["state", "tickets", "releases", "live"].map((k) => got.filter((u) => u.endsWith("/" + k)).length);
    check(`${vp.name}: the first view asks for its state, tickets, releases and live stream once each (${asked.join(" ")})`, asked.every((n) => n === 1));
    await p.goto(base + "/?view=milestones"); await settle();
    if (vp.width < 700) {
      const box = await p.evaluate(() => { const d = document.querySelector("dialog.obeya-wide[open]"); if (!d) return null; const b = d.getBoundingClientRect(); return [b.left, b.top, b.width, b.height, innerWidth, innerHeight].map(Math.round); });
      check(`${vp.name}: Milestones fills the screen (${JSON.stringify(box)})`, !!box && box[0] === 0 && box[1] === 0 && box[2] === box[4] && box[3] === box[5]);
    }
    const sheet = await p.evaluate(() => /** @type {HTMLLinkElement | null} */ (document.querySelector('link[data-obeya-css="obeya-board"]'))?.getAttribute("href") || "");
    check(`${vp.name}: Milestones links its hashed stylesheet (${sheet})`, /\/assets\/obeya-board\.[0-9a-f]{8}\.css$/.test(new URL(sheet, base).pathname));
  });

  // Search on a fresh page: the box keeps focus and what is typed while its
  // results load, on a phone through the bar's toggle.
  await part(`${vp.name}: search on a fresh page`, async () => {
    const { p, settle } = await open(vp);
    await p.goto(base + "/"); await settle();
    if (vp.width < 700) await p.click("#obeya-search-toggle"); else await p.keyboard.press("/");
    await p.keyboard.type("wiz");
    // Read once the results for the words are drawn, as they load.
    await till(() => p.evaluate(() => { const r = document.getElementById("obeya-results"); return !!r && !r.hidden && r.childElementCount > 0 && !r.querySelector(".obeya-searching"); }));
    await settle();
    const s = await p.evaluate(() => ({ at: document.activeElement?.id, open: document.body.classList.contains("obeya-search-open"),
      q: /** @type {HTMLInputElement} */ (document.querySelector("#obeya-q")).value }));
    check(`${vp.name}: search on a fresh page keeps focus and what is typed (${JSON.stringify(s)})`, s.at === "obeya-q" && s.q === "wiz" && (vp.kind === "desktop" || s.open));
    const over = await past(p, vp.width);
    check(`${vp.name}: search open and filled, the bar fits the screen (${over.join("; ")})`, !over.length);
    if (vp.kind === "desktop") {
      // The same bar at a narrower desktop: the search box may not hold the
      // page wider than the window. The fixture's demo bar fits at the
      // full 1280, so this is where the squeeze shows: past about 1158 px
      // the account control sits beyond the edge with search open. #469:
      // every desktop entry of the list runs it, squeezed below its own
      // width, so an entry between 700 and 1200 px cannot skip the check;
      // phone widths keep their checks above.
      const narrow = { width: Math.min(1100, vp.width - 180), height: vp.height };
      await p.setViewportSize(narrow);
      await p.evaluate(() => document.querySelector("#obeya-q")?.focus());
      const over11 = await past(p, narrow.width);
      check(`${vp.name}: search open and filled at ${narrow.width} px, the bar fits the screen (${over11.join("; ")})`, !over11.length);
    }
  });

  // #469: the bar-fit check with teeth. The #462 overflow came from real
  // data, a long login or repo name typed into search, so the check types
  // the fixture's long-name sample, read from the served tickets rather
  // than copied here, and fits at every desktop width the squeeze gives.
  if (vp.kind === "desktop") await part(`${vp.name}: the bar fits the fixture's long names`, async () => {
    const { p, settle } = await open(vp);
    const seen = await (await fetch(server + "/api/f/acme-web/tickets")).json();
    const longs = (Array.isArray(seen.tickets) ? seen.tickets : []).map((t) => String(t.title || ""))
      .filter((t) => t.split(/\s+/).some((w) => w.length >= 19));
    check(`${vp.name}: the fixture carries one long-name sample (${JSON.stringify(longs)})`,
      longs.length === 1 && longs[0].length === 43);
    if (longs.length !== 1) return;
    const title = longs[0];
    const word = title.split(/\s+/).reduce((a, w) => (w.length > a.length ? w : a), "");
    check(`${vp.name}: the sample's longest word is the documented nineteen characters (${word})`,
      word.length === 19);
    const fill = async (/** @type {string} */ text) => {
      await p.evaluate(() => { const q = /** @type {HTMLInputElement} */ (document.querySelector("#obeya-q")); q.focus(); q.select(); });
      await p.keyboard.type(text, { delay: 0 });
      await till(() => p.evaluate(() => { const r = document.getElementById("obeya-results"); return !!r && !r.hidden && !r.querySelector(".obeya-searching"); }));
      await settle();
    };
    await p.goto(base + "/"); await settle();
    await p.keyboard.press("/");
    await fill(title);
    let over = await past(p, vp.width);
    check(`${vp.name}: search filled with the ${title.length}-character name, the bar fits the screen at ${vp.width} px (${over.join("; ")})`, !over.length);
    const narrow = { width: Math.min(1100, vp.width - 180), height: vp.height };
    await p.setViewportSize(narrow);
    await p.evaluate(() => document.querySelector("#obeya-q")?.focus());
    over = await past(p, narrow.width);
    check(`${vp.name}: the ${title.length}-character name at ${narrow.width} px, the bar fits the screen (${over.join("; ")})`, !over.length);
    await fill(word);
    over = await past(p, narrow.width);
    check(`${vp.name}: the ${word.length}-character word at ${narrow.width} px, the bar fits the screen (${over.join("; ")})`, !over.length);
  });

  // Focus the first time a part loaded later opens, with its render module
  // slow to come: the part says it is busy until it is drawn.
  await part(`${vp.name}: focus the first time a part opens`, async () => {
    const { p, settle } = await open(vp);
    await p.route(/\.render\.js$/, async (r) => { if (!/obeya-(topbar|side|chat|composer|parts)\./.test(r.request().url())) await wait(400); await r.continue(); });
    await p.goto(base + "/t/431"); await settle();
    await p.focus("#obeya-tasks-btn"); await p.keyboard.press("Enter");
    const mega = await till(() => p.evaluate(() => !!document.activeElement?.closest("#obeya-mega")));
    check(`${vp.name}: Tasks opened by keyboard the first time puts focus in the menu`, mega);
    await p.keyboard.press("Escape");
    await till(() => p.evaluate(() => document.querySelector("#obeya-tasks-btn")?.getAttribute("aria-expanded") !== "true"));
    // Every state the ticket view goes through as it opens, as it changes.
    await p.evaluate(() => {
      const d = /** @type {HTMLElement} */ (document.querySelector("#obeya-sheet")), w = /** @type {any} */ (window);
      const now = () => d.getAttribute("aria-busy") + "/" + !!d.querySelector(".obeya-close");
      w.__said = [];
      w.__watch = new MutationObserver(() => w.__said.push(now()));
      w.__watch.observe(d, { attributes: true, childList: true, subtree: true });
    });
    await p.click(".obeya-topic-open");
    const sheet = await till(() => p.evaluate(() => /** @type {HTMLElement} */ (document.activeElement).matches("#obeya-sheet .obeya-close")));
    /** @type {string[]} */
    const said = await p.evaluate(() => { const w = /** @type {any} */ (window); w.__watch.disconnect(); return w.__said; });
    check(`${vp.name}: the ticket view the first time says it is busy until drawn (${[...new Set(said)].join(" ")})`, !said.includes("false/false"));
    check(`${vp.name}: the ticket view the first time puts focus on its close`, sheet);
    await p.keyboard.press("Escape");
    await till(() => count(p, "dialog#obeya-sheet[open]"), (n) => n === 0);
    await p.click("#obeya-tasks-btn");
    await p.click("#obeya-mega >> text=View all tasks");
    const good = (/** @type {any} */ list) => list.inside && list.id === "obeya-list-filter";
    const list = await till(() => p.evaluate(() => ({ id: document.activeElement?.id, inside: !!document.activeElement?.closest("dialog#obeya-list[open]") })), good);
    check(`${vp.name}: a list the first time puts focus on its filter (${JSON.stringify(list)})`, good(list));
  });

  // Milestones opened again starts at the top of each column. On a phone
  // the columns do not scroll on their own.
  if (vp.width >= 700) await part(`${vp.name}: Milestones opened again`, async () => {
    const { p, settle } = await open(vp);
    await p.goto(base + "/?view=milestones"); await settle();
    // The column with the most to scroll: current holds only patches.
    const tallest = () => { const ls = /** @type {HTMLElement[]} */ ([...document.querySelectorAll(".obeya-board-list")]); return ls.reduce((a, l, i) => (l.scrollHeight - l.clientHeight > ls[a].scrollHeight - ls[a].clientHeight ? i : a), 0); };
    const col = await p.evaluate(`(${tallest})()`);
    const was = await p.evaluate((i) => { const l = /** @type {HTMLElement} */ (document.querySelectorAll(".obeya-board-list")[i]); l.scrollTop = 120; l.dispatchEvent(new Event("scroll")); return l.scrollTop; }, col);
    await p.keyboard.press("Escape");
    await till(() => count(p, "dialog#obeya-sheet[open]"), (n) => n === 0);
    await p.click("#obeya-milestones");
    await p.click("#obeya-mega >> text=Open the Milestones view");
    await till(() => count(p, "dialog#obeya-sheet[open] .obeya-board-list"));
    await settle();
    const now = await p.evaluate((i) => /** @type {HTMLElement} */ (document.querySelectorAll(".obeya-board-list")[i]).scrollTop, col);
    check(`${vp.name}: Milestones opened again starts at the top (was ${was}, now ${now})`, was > 0 && now === 0);
    // Epics fold by the real layout: a column that fits shows them open,
    // one that does not starts with them folded.
    const folds = await p.evaluate(() => [...document.querySelectorAll(".obeya-board-list")].map((l) => {
      const ds = /** @type {HTMLDetailsElement[]} */ ([...l.querySelectorAll("details.obeya-bg")]);
      return !ds.length ? "none" : ds.every((d) => !d.open) ? "folded" : ds.every((d) => d.open) && l.scrollHeight <= l.clientHeight + 1 ? "open" : "wrong";
    }));
    check(`${vp.name}: Milestones folds the epics of a column that does not fit (${folds.join(" ")})`, !folds.includes("wrong") && folds.includes("folded"));
    // A card held for a second lifts, and not before: the page notes when
    // the press came and when the card lifted, by its own clock.
    const rank = ".obeya-board-list > .obeya-board-card:not(.obeya-frozen-card):not(.obeya-done) .obeya-bc-rank";
    await p.evaluate((sel) => document.querySelector(sel)?.scrollIntoView({ block: "center" }), rank); await still(p);
    const box = await p.evaluate((sel) => { const r = document.querySelector(sel)?.getBoundingClientRect(); return r ? { x: r.x + r.width / 2, y: r.y + r.height / 2 } : null; }, rank);
    let quick = true, held = false;
    if (box) {
      await p.evaluate(() => {
        const w = /** @type {any} */ (window);
        w.__down = 0; w.__lift = 0;
        document.addEventListener("pointerdown", () => { w.__down = performance.now(); }, { capture: true, once: true });
        const seen = new MutationObserver(() => { if (document.querySelector(".obeya-board-card.obeya-armed")) { w.__lift = performance.now(); seen.disconnect(); } });
        seen.observe(document.body, { subtree: true, attributes: true, attributeFilter: ["class"] });
      });
      await p.mouse.move(box.x, box.y); await p.mouse.down();
      const took = await till(() => p.evaluate(() => { const w = /** @type {any} */ (window); return w.__lift ? w.__lift - w.__down : 0; }), (t) => t > 0, HOLD + DEADLINE);
      quick = took > 0 && took < HOLD;
      held = took > 0;
      await p.mouse.up();
    }
    check(`${vp.name}: a card lifts only once held for a second`, !!box && !quick && held);
  });

  // Hold to drag where a hand is never still: the press wanders 3 to 8 px
  // while it is held, as a real one does, then the card is carried below
  // the unit after it and let go. A mouse on a wide screen, a finger on a
  // phone's touch screen. (A browser's own drag and drop started at the
  // first few pixels and lost such a press.)
  await part(`${vp.name}: hold to drag with a wandering hand`, async () => {
    const touch = vp.width < 700;
    const { ctx, p, wrong, settle, quiet } = await open(vp, { touch });
    await p.goto(base + "/?view=milestones"); await settle();
    // A list with a loose card that can move and a unit after it.
    const pick = () => p.evaluate(() => {
      const spot = (/** @type {Element} */ c) => c.matches(".obeya-board-group, .obeya-board-card:not(.obeya-done)");
      const key = (/** @type {Element} */ c) => /** @type {HTMLElement} */ (c.matches(".obeya-board-card") ? c : c.querySelector(".obeya-board-card"))?.dataset.obeyaN || "";
      const lists = [...document.querySelectorAll(".obeya-board-list")];
      for (let li = 0; li < lists.length; li++) {
        const all = [...lists[li].children].filter(spot);
        const i = all.findIndex((c, k) => k < all.length - 1 && c.matches(".obeya-board-card:not(.obeya-frozen-card)"));
        if (i >= 0) return { li, n: key(all[i]), next: key(all[i + 1]) };
      }
      return null;
    });
    const order = (/** @type {number} */ li) => p.evaluate((li) => [...document.querySelectorAll(".obeya-board-list")[li].children]
      .filter((c) => c.matches(".obeya-board-group, .obeya-board-card:not(.obeya-done)"))
      .map((c) => /** @type {HTMLElement} */ (c.matches(".obeya-board-card") ? c : c.querySelector(".obeya-board-card"))?.dataset.obeyaN || ""), li);
    const at = await pick();
    let lifted = false, before = /** @type {string[]} */ ([]), after = /** @type {string[]} */ ([]), route = "";
    const landed = (/** @type {string[]} */ after) => !!at && after.indexOf(at.n) === after.indexOf(at.next) + 1 && after.length === before.length;
    if (at) {
      before = await order(at.li);
      const box = (/** @type {string} */ n) => p.evaluate((n) => {
        const c = /** @type {HTMLElement} */ (document.querySelector('.obeya-board-card[data-obeya-n="' + n + '"]'));
        const u = /** @type {HTMLElement} */ (c.closest(".obeya-board-group") || c);
        const r = u.getBoundingClientRect(), k = c.querySelector(".obeya-bc-rank")?.getBoundingClientRect() || r;
        return { x: k.x + k.width / 2, y: k.y + k.height / 2, top: r.top, bottom: r.bottom, left: r.left + 20 };
      }, n);
      await p.evaluate((n) => document.querySelector('.obeya-board-card[data-obeya-n="' + n + '"]')?.scrollIntoView({ block: "center" }), at.n); await still(p);
      const a = await box(at.n), b = await box(at.next);
      // Below the middle of the unit after it: it lands after that unit.
      const to = { x: b.left + 30, y: b.top + (b.bottom - b.top) * 0.75 };
      const jitter = [[3, 2], [-4, 5], [6, -3], [8, 2], [-2, -6], [5, 5]];
      const path = Array.from({ length: 8 }, (_, k) => ({ x: a.x + (to.x - a.x) * (k + 1) / 8, y: a.y + (to.y - a.y) * (k + 1) / 8 }));
      const armed = () => p.evaluate((n) => !!document.querySelector('.obeya-board-card.obeya-armed[data-obeya-n="' + n + '"]'), at.n);
      const shows = () => p.evaluate(() => !!document.querySelector(".obeya-drop-before, .obeya-drop-end"));
      /** The hand wanders while it holds, until the card lifts. @param {(x: number, y: number) => Promise<unknown>} move */
      const wander = async (move) => { let k = 0; return !!await till(async () => { const [dx, dy] = jitter[k++ % jitter.length]; await move(a.x + dx, a.y + dy); return armed(); }, Boolean, HOLD + DEADLINE); };
      if (!touch) {
        await p.mouse.move(a.x, a.y); await p.mouse.down();
        lifted = await wander((x, y) => p.mouse.move(x, y));
        for (const q of path) { await p.mouse.move(q.x, q.y); await frame(p); }
        await till(shows);
        await p.mouse.up();
      } else {
        const cdp = await ctx.newCDPSession(p);
        /** @param {string} type @param {{ x: number, y: number }[]} pts */
        const touchAt = (type, pts) => cdp.send("Input.dispatchTouchEvent", { type, touchPoints: pts.map((q) => ({ x: q.x, y: q.y, id: 1 })) });
        await touchAt("touchStart", [a]);
        lifted = await wander((x, y) => touchAt("touchMove", [{ x, y }]));
        for (const q of path) { await touchAt("touchMove", [q]); await frame(p); }
        await till(shows);
        await touchAt("touchEnd", []);
      }
      after = await till(() => order(at.li), landed);
      await quiet(); await still(p);
      route = p.url();
    }
    const was = at ? before.indexOf(at.next) : -1;
    check(`${vp.name}: a card held with a wandering ${touch ? "finger" : "mouse"} lifts after a second`, !!at && lifted);
    check(`${vp.name}: carried below the next unit and let go, it lands after it (${before.join(" ")} -> ${after.join(" ")})`,
      !!at && was >= 0 && landed(after));
    check(`${vp.name}: the hold opened nothing and left nothing behind ${wrong.join("; ")}`, /view=milestones/.test(route) && !wrong.length
      && await p.evaluate(() => !document.querySelector(".obeya-ghost, .obeya-armed, .obeya-holding, .obeya-dragging, .obeya-drop-before, .obeya-drop-end")));
    // A finger that moves before the hold ends scrolls the board and drags nothing.
    if (touch) {
      const cdp = await ctx.newCDPSession(p);
      const body = () => p.evaluate(() => /** @type {HTMLElement} */ (document.querySelector(".obeya-board-body")).scrollTop);
      const c = await p.evaluate(() => {
        const k = document.querySelector(".obeya-board-list > .obeya-board-card:not(.obeya-frozen-card):not(.obeya-done) .obeya-bc-rank");
        k?.scrollIntoView({ block: "center" });
        const r = k?.getBoundingClientRect();
        return r ? { x: r.x + r.width / 2, y: r.y + r.height / 2 } : null;
      });
      await still(p);
      const s0 = await body();
      let moved = false;
      if (c) {
        await cdp.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ x: c.x, y: c.y, id: 2 }] });
        for (let k = 1; k <= 8; k++) { await frame(p); await cdp.send("Input.dispatchTouchEvent", { type: "touchMove", touchPoints: [{ x: c.x, y: c.y - k * 20, id: 2 }] }); }
        await pastHold(p);
        moved = await p.evaluate(() => !!document.querySelector(".obeya-armed, .obeya-ghost"));
        await cdp.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
      }
      const s1 = await till(body, (s) => s > s0);
      check(`${vp.name}: a finger that moves before the hold scrolls the board and lifts nothing (${s0} -> ${s1})`, !!c && !moved && s1 > s0);
    }
  });

  // Escape while a card is lifted puts it back and keeps the board open; a
  // new drawing of the board during a hold ends it, with no copy left
  // behind and nothing moved. A mouse at either width.
  await part(`${vp.name}: Escape and a new drawing during a hold`, async () => {
    const { p, wrong, settle, quiet } = await open(vp);
    await p.goto(base + "/?view=milestones"); await settle();
    // A loose card that moves, and an arrow in another list to press while it is held.
    const at = await p.evaluate(() => {
      const lists = [...document.querySelectorAll(".obeya-board-list")];
      const loose = (/** @type {Element} */ l) => l.querySelector(":scope > .obeya-board-card:not(.obeya-frozen-card):not(.obeya-done)");
      const li = lists.findIndex((l) => loose(l) && lists.some((k) => k !== l && k.querySelector(".obeya-board-card:not(.obeya-frozen-card):not(.obeya-done) .obeya-bc-btn:not([disabled])")));
      return li < 0 ? null : { li, n: /** @type {HTMLElement} */ (loose(lists[li])).dataset.obeyaN || "" };
    });
    const order = () => p.evaluate((li) => [...document.querySelectorAll(".obeya-board-list")[li].querySelectorAll(".obeya-board-card:not(.obeya-done)")]
      .map((c) => /** @type {HTMLElement} */ (c).dataset.obeyaN).join(" "), at ? at.li : 0);
    const left = () => p.evaluate(() => [...document.querySelectorAll(".obeya-ghost, .obeya-armed, .obeya-holding, .obeya-dragging, .obeya-drop-before, .obeya-drop-end")].map((e) => e.className).join("; "));
    const where = () => p.evaluate((n) => {
      const c = document.querySelector('.obeya-board-card[data-obeya-n="' + n + '"]');
      c?.scrollIntoView({ block: "center" });
      const r = c?.querySelector(".obeya-bc-rank")?.getBoundingClientRect();
      return r ? { x: r.x + r.width / 2, y: r.y + r.height / 2 } : null;
    }, at?.n);
    /** @param {{ x: number, y: number }} a */
    const carry = async (a) => { for (let k = 1; k <= 6; k++) { await p.mouse.move(a.x + k * 4, a.y + k * 30); await frame(p); } };
    const has = (/** @type {string} */ sel) => p.evaluate((sel) => !!document.querySelector(sel), sel);
    let esc = { lifted: false, ghost: false, after: "?", open: false, was: "", now: "" };
    let redraw = { drawn: false, after: "?", was: "", now: "" };
    if (at) {
      // Escape.
      let a = await where(); await still(p); a = await where();
      esc.was = await order();
      if (a) {
        await p.mouse.move(a.x, a.y); await p.mouse.down();
        esc.lifted = await till(() => has(".obeya-board-card.obeya-armed"), Boolean, HOLD + DEADLINE);
        await carry(a);
        esc.ghost = await has(".obeya-ghost");
        await p.keyboard.press("Escape");
        esc.after = await till(left, (s) => s === "");
        await p.mouse.up(); await quiet(); await still(p);
        esc.open = (await count(p, "dialog#obeya-sheet[open]")) === 1 && /view=milestones/.test(p.url());
        esc.now = await order();
      }
      // A new drawing during the hold: an arrow pressed in another list.
      a = await where(); await still(p); a = await where();
      redraw.was = await order();
      if (a) {
        await p.mouse.move(a.x, a.y); await p.mouse.down();
        await till(() => has(".obeya-board-card.obeya-holding"));
        await p.evaluate((li) => {
          const w = /** @type {any} */ (window);
          w.__held = document.querySelector(".obeya-board-card.obeya-holding");
          const other = [...document.querySelectorAll(".obeya-board-list")].find((l, k) => k !== li && l.querySelector(".obeya-board-card:not(.obeya-frozen-card):not(.obeya-done) .obeya-bc-btn:not([disabled])"));
          /** @type {HTMLElement} */ (other?.querySelector(".obeya-board-card:not(.obeya-frozen-card):not(.obeya-done) .obeya-bc-btn:not([disabled])"))?.click();
        }, at.li);
        await p.waitForFunction(() => !(/** @type {any} */ (window).__held?.isConnected), null, { timeout: 5000 }).catch(timedOut);
        redraw.drawn = await p.evaluate(() => !!(/** @type {any} */ (window).__held) && !(/** @type {any} */ (window).__held.isConnected));
        await pastHold(p);
        await carry(a);
        redraw.after = await left();
        await p.mouse.up(); await quiet(); await still(p);
        redraw.now = await order();
      }
    }
    check(`${vp.name}: Escape puts a lifted card back and keeps the board open (${JSON.stringify(esc)})`, !!at && esc.lifted && esc.ghost && esc.after === "" && esc.open && esc.now === esc.was);
    check(`${vp.name}: a new drawing of the board during a hold leaves no copy and moves nothing (${JSON.stringify(redraw)})`, !!at && redraw.drawn && redraw.after === "" && redraw.now === redraw.was);
    check(`${vp.name}: and nothing went wrong ${wrong.join("; ")}`, !wrong.length);
  });

  // A side tab pressed while a menu is open closes the menu, as any click
  // outside it does. On a phone the menu covers the side.
  if (vp.width >= 700) await part(`${vp.name}: a side tab and an open menu`, async () => {
    const { p, settle } = await open(vp);
    await p.goto(base + "/"); await settle();
    const expanded = () => p.evaluate(() => document.querySelector("#obeya-tasks-btn")?.getAttribute("aria-expanded"));
    await p.click("#obeya-tasks-btn");
    check(`${vp.name}: Tasks opens its menu`, (await till(expanded, (x) => x === "true")) === "true");
    await p.click('#obeya-side [role="tab"][data-obeya-pane="obeya-epics"]');
    const shut = (await till(expanded, (x) => x === "false")) === "false";
    check(`${vp.name}: a side tab closes an open menu`, shut);
  });

  // The chat's head and, on a wide screen, the logbook column: what jsdom
  // does not lay out. The column folds into the chat's corner and comes
  // back, a reload keeps it put away, and the side's handle resizes it by
  // keyboard.
  await part(`${vp.name}: the chat's head and the logbook`, async () => {
    const { p, settle } = await open(vp);
    await p.goto(base + "/t/427"); await settle();
    const head = await p.evaluate(() => {
      const t = /** @type {HTMLElement} */ (document.querySelector("#obeya-topic .obeya-topic-title")), fs = parseFloat(getComputedStyle(t).fontSize);
      const tag = document.querySelector("#obeya-topic .obeya-tag.obeya-k-ticket"), who = document.querySelector("#obeya-topic .obeya-chat-who");
      return { fs, tag: !!tag && getComputedStyle(tag).display, who: !!who && getComputedStyle(who).display };
    });
    check(`${vp.name}: the chat's title is 20 to 26 px, with no Ticket tag and no chat id (${JSON.stringify(head)})`, head.fs >= 20 && head.fs <= 26 && head.tag === "none" && head.who === "none");
    if (vp.width >= 1200) {
      const cols = () => p.evaluate(() => {
        const log = /** @type {HTMLElement} */ (document.getElementById("obeya-log")).getBoundingClientRect(), chat = /** @type {HTMLElement} */ (document.querySelector(".obeya-chat")).getBoundingClientRect();
        const named = [...document.querySelectorAll("#obeya-progress .obeya-sn b")].filter((b) => getComputedStyle(b).visibility === "visible").map((b) => b.textContent);
        const show = document.querySelector("#obeya-topic .obeya-log-show");
        return { log: Math.round(log.width), right: Math.round(log.right), chat: Math.round(chat.width), named, more: document.querySelector("#obeya-log .obeya-log-more")?.textContent || "",
          show: show ? Math.round(show.getBoundingClientRect().width) : 0, ghosts: document.querySelectorAll(".obeya-log-ghost").length, kept: localStorage.getItem("obeya-log-hidden") };
      });
      const shown = await cols();
      check(`${vp.name}: a filed ticket's chat has its logbook at the right edge (${JSON.stringify(shown)})`, shown.log >= 280 && shown.right <= vp.width - 20 && shown.right >= vp.width - 30);
      check(`${vp.name}: beside it the tracker names only the stage the ticket is at (${shown.named.join(", ")})`, shown.named.length === 1);
      check(`${vp.name}: a long text with comments below is held, with a press to read it all`, shown.more === "Show the whole ticket");
      await p.click("#obeya-log .obeya-log-hide");
      const away = (/** @type {any} */ hidden) => hidden.log === 0 && hidden.show > 0 && hidden.chat > shown.chat + 200 && hidden.ghosts === 0 && hidden.kept === "1";
      const hidden = await till(cols, away);
      check(`${vp.name}: put away, it folds into the chat's corner and the chat widens (${JSON.stringify(hidden)})`, away(hidden));
      await p.reload(); await settle();
      const kept = (/** @type {any} */ again) => again.log === 0 && again.show > 0;
      check(`${vp.name}: a reload keeps it put away`, kept(await till(cols, kept)));
      await p.click("#obeya-topic .obeya-log-show");
      const returned = (/** @type {any} */ back) => back.log === shown.log && back.chat === shown.chat && back.show === 0 && back.kept === null;
      const back = await till(cols, returned);
      check(`${vp.name}: brought back, the chat narrows again (${JSON.stringify(back)})`, returned(back));
      const side = () => p.evaluate(() => Math.round(/** @type {HTMLElement} */ (document.getElementById("obeya-side")).getBoundingClientRect().width));
      const was = await side();
      await p.focus("#obeya-grip-side"); await p.keyboard.press("ArrowRight"); await p.keyboard.press("Shift+ArrowRight");
      const now = await till(side, (w) => w === was + 80);
      await p.dblclick("#obeya-grip-side");
      const reset = await till(side, (w) => w === was);
      check(`${vp.name}: the side's handle widens it by keyboard, and a double click puts it back (${was}, ${now}, ${reset})`, now === was + 80 && reset === was);
    }
  });

  // Frozen work and a change to a ticket's text (D6), on a first load of a
  // fresh world: the box asks how it goes, and the change card draws, its
  // Change it starting a request in the box.
  if (vp.width >= 700) await part(`${vp.name}: frozen work and the change card`, async () => {
    const { p, wrong, settle } = await open(vp);
    // #440 is being built with its preview up, shown under the logbook (D40).
    await p.route(/^https:\/\/uat-470\.acme\.tehas\//, (r) => r.fulfill({ status: 200, contentType: "text/html", body: "<!doctype html><title>The preview</title><body>Preview</body>" }));
    await p.goto(base + "/t/440"); await settle();
    const ph = await p.locator("#obeya-box").getAttribute("placeholder");
    check(`${vp.name}: a frozen ticket's box asks how the work goes, on a first load (${ph})`, ph === "Ask how the work on #440 is going");
    // Typed into once the composer is drawn, so the words reach its box.
    await p.goto(base + "/t/443"); await settle();
    await p.locator("#obeya-box").fill("Change it so the page also says when they asked");
    await p.keyboard.press("Enter");
    await p.locator(".obeya-edit ins.obeya-edit-in").first().waitFor({ timeout: 15000 }).catch(timedOut);
    const card = await p.evaluate(() => {
      const c = document.querySelector(".obeya-edit");
      return c && { out: [...c.querySelectorAll("del")].map((d) => d.textContent), in: [...c.querySelectorAll("ins")].map((d) => d.textContent), shown: getComputedStyle(c).visibility };
    });
    check(`${vp.name}: the change card marks the line out and the line in (${JSON.stringify(card)})`, !!card && card.shown === "visible"
      && card.out.includes("It works the way it is described here.") && card.in.includes("The page also says when they asked."));
    await p.locator(".obeya-edit .obeya-btn", { hasText: "Change it" }).click();
    const box = await till(() => p.locator("#obeya-box").inputValue(), (v) => v === "Change the ticket: ");
    check(`${vp.name}: Change it on the card starts a request in the box (${box})`, box === "Change the ticket: ");
    check(`${vp.name}: the change card breaks nothing ${wrong.join("; ")}`, !wrong.length);
  });

  // The release presses (D10): Prepare asks first, then Approve opens its
  // dialog over the board, whole within the screen, and its UAT preview
  // frames within the page's policy.
  await part(`${vp.name}: the release presses`, async () => {
    const { p, wrong, settle } = await open(vp);
    await p.goto(base + "/?view=milestones"); await settle();
    const patch = p.locator(".obeya-board-col .obeya-rel-press", { hasText: "Prepare patch" });
    const off = await p.locator(".obeya-board-col .obeya-rel-press", { hasText: "Prepare release" }).isDisabled().catch(() => false);
    check(`${vp.name}: Milestones shows both release presses, the minor off`, (await patch.count()) === 1 && off);
    await patch.click();
    await p.locator("#obeya-confirm .obeya-btn", { hasText: "Prepare patch 0.8.1" }).click();
    const approve = p.locator(".obeya-board-col .obeya-rel-press", { hasText: "Approve patch 0.8.1" });
    await approve.waitFor({ timeout: 15000 }).catch(timedOut);
    check(`${vp.name}: once prepared, the press reads Approve`, (await approve.count()) === 1);
    if (await approve.count()) {
      await approve.click();
      const dlg = p.locator("dialog#obeya-release[open]");
      const opened = async () => (await dlg.count()) === 1 && (await dlg.locator(".obeya-rel-log h4").count()) === 2;
      check(`${vp.name}: Approve opens its dialog, with the changelog`, await till(opened));
      await still(p);
      const out = await past(p, vp.width);
      check(`${vp.name}: the Approve dialog fits the screen (${out.join("; ")})`, !out.length);
      await dlg.locator(".obeya-btn", { hasText: "Open UAT" }).click();
      check(`${vp.name}: Open UAT opens the preview over it`, (await till(() => count(p, "dialog.obeya-preview[open] iframe"), (n) => n === 1)) === 1);
      const csp = await p.evaluate(() => /** @type {any} */ (window).__csp);
      check(`${vp.name}: the release presses break no policy (${csp.join("; ")})`, !csp.length);
    }
    // The sample's UAT address serves nothing here.
    const bad = wrong.filter((w) => !/uat-480/.test(w));
    check(`${vp.name}: the release presses log nothing wrong (${bad.join("; ")})`, !bad.length);
  });

  // Closing a ticket (D15): its dialog fits the screen, Duplicate asks for
  // the ticket with the browser's own validation and suggestions, and
  // "Close #n" asks first, over the dialog.
  await part(`${vp.name}: closing a ticket`, async () => {
    const { p, wrong, settle, quiet } = await open(vp);
    // Each close the page asks the server for: closing nothing is asking
    // for none, whenever its note would be drawn.
    /** @type {string[]} */
    const closes = [];
    p.on("request", (/** @type {any} */ r) => { if (r.method() === "POST" && /"kind":"close"/.test(r.postData() || "")) closes.push(r.url()); });
    await p.goto(base + "/t/446"); await settle();
    await pressIn(p, "#obeya-presses", "Close ticket");
    const dlg = p.locator("dialog#obeya-closing[open]");
    await dlg.waitFor({ timeout: DEADLINE }).catch(timedOut);
    check(`${vp.name}: Close ticket opens its dialog`, (await dlg.count()) === 1);
    if (await dlg.count()) {
      await dlg.locator("label.obeya-close-kind", { hasText: "Duplicate" }).click();
      const dup = dlg.locator(".obeya-close-dup input");
      await dup.fill("search");
      const fits = (/** @type {any} */ look) => look.inside && look.shown && look.options >= 1;
      // The suggestions come from the tickets, a moment after the words.
      const look = await till(() => p.evaluate(() => {
        const d = /** @type {HTMLElement} */ (document.querySelector("dialog#obeya-closing")), i = /** @type {HTMLInputElement} */ (d.querySelector(".obeya-close-dup input"));
        const b = d.getBoundingClientRect();
        return { inside: b.left >= 0 && b.top >= 0 && b.right <= innerWidth + 1 && b.bottom <= innerHeight + 1, shown: i.offsetWidth > 0, options: i.list ? i.list.options.length : 0 };
      }), fits);
      check(`${vp.name}: the Close dialog fits the screen, with Duplicate of and its suggestions (${JSON.stringify(look)})`, fits(look));
      await dup.fill("");
      // Nothing may be asked: read once the press has had its answer, if
      // it asked for one, and anything it drew has ended.
      await dlg.locator("button[type=submit]").click(); await quiet(); await still(p);
      const held = await p.evaluate(() => ({ invalid: !!document.querySelector("dialog#obeya-closing .obeya-close-dup input:invalid"), asked: /** @type {HTMLDialogElement} */ (document.getElementById("obeya-confirm")).open }));
      check(`${vp.name}: with no ticket named the browser says so and nothing is asked (${JSON.stringify(held)})`, held.invalid && !held.asked);
      await dup.fill("#432"); await dlg.locator("button[type=submit]").click();
      const q = p.locator("dialog#obeya-confirm[open] h2");
      await q.waitFor({ timeout: DEADLINE }).catch(timedOut);
      check(`${vp.name}: Close #446 asks first, over the dialog`, (await q.count()) === 1 && (await q.textContent()) === "Close #446 as a duplicate of #432?");
      await still(p);
      const out = await past(p, vp.width);
      check(`${vp.name}: the question fits the screen (${out.join("; ")})`, !out.length);
      await p.keyboard.press("Escape");
      await till(() => count(p, "dialog#obeya-confirm[open]"), (n) => n === 0);
      await p.keyboard.press("Escape");
      await till(() => count(p, "dialog#obeya-closing[open], dialog#obeya-confirm[open]"), (n) => n === 0);
      await quiet();
      check(`${vp.name}: Escape leaves both, and closes nothing (${closes.length} asked)`, (await count(p, "dialog#obeya-closing[open], dialog#obeya-confirm[open]")) === 0
        && !closes.length && (await p.locator(".obeya-note", { hasText: "closed #446" }).count()) === 0);
      // By keyboard: arrowing through the ways keeps focus on them, and
      // once it is closed focus is somewhere real, not lost to the page.
      await pressIn(p, "#obeya-presses", "Close ticket");
      await dlg.waitFor({ timeout: DEADLINE }).catch(timedOut);
      await p.keyboard.press("ArrowDown"); await p.keyboard.press("ArrowDown");
      const way = await till(() => p.evaluate(() => { const a = /** @type {HTMLInputElement} */ (document.activeElement); return a && a.type === "radio" ? a.value : a ? a.tagName : ""; }), (w) => w === "duplicate");
      check(`${vp.name}: arrowing to Duplicate keeps focus on the ways (${way})`, way === "duplicate");
      await p.keyboard.press("Enter");
      const caught = (/** @type {any} */ stuck) => !stuck.asked && !!stuck.at;
      const stuckNow = () => p.evaluate(() => ({ asked: /** @type {HTMLDialogElement} */ (document.getElementById("obeya-confirm")).open, at: document.activeElement?.matches(".obeya-close-dup input") }));
      // Focus comes first; whether anything is asked is read once the press
      // has had its answer and what it drew has ended.
      await till(stuckNow, (s) => !!s.at);
      await quiet(); await still(p);
      const stuck = await stuckNow();
      check(`${vp.name}: an empty Duplicate of takes focus and asks nothing (${JSON.stringify(stuck)})`, caught(stuck));
      await p.keyboard.down("Shift"); await p.keyboard.press("Tab"); await p.keyboard.up("Shift");
      await p.keyboard.press("ArrowUp"); await p.keyboard.press("ArrowUp"); await frame(p);
      await dlg.locator("button[type=submit]").press("Enter");
      const asked = p.locator("dialog#obeya-confirm[open] h2");
      await asked.waitFor({ timeout: DEADLINE }).catch(timedOut);
      check(`${vp.name}: switched to Done, the hidden field holds nothing back`, (await asked.count()) === 1 && (await asked.textContent()) === "Close #446 as done?");
      await p.locator("dialog#obeya-confirm[open] .obeya-danger").press("Enter");
      await till(() => p.evaluate(() => !document.querySelector("dialog#obeya-closing[open], dialog#obeya-confirm[open]")));
      const focus = await till(() => p.evaluate(() => document.activeElement && document.activeElement !== document.body ? document.activeElement.id || document.activeElement.className : "body"), (f) => f === "obeya-box");
      // The press that opened it is gone with the close; the chat's box has it.
      check(`${vp.name}: once closed, focus is on the chat's box, not lost (${focus})`, focus === "obeya-box");
    }
    const csp = await p.evaluate(() => /** @type {any} */ (window).__csp);
    check(`${vp.name}: the Close dialog breaks no policy (${csp.join("; ")})`, !csp.length);
    check(`${vp.name}: the Close dialog logs nothing wrong (${wrong.join("; ")})`, !wrong.length);
  });

  // Back and forward: a chat opened from the list, and the ticket view over a chat.
  await part(`${vp.name}: back and forward`, async () => {
    const { p, settle } = await open(vp);
    await p.goto(base + "/"); await settle();
    const start = p.url();
    if (vp.width < 700) await p.click("#obeya-side-toggle");
    await p.locator("#obeya-chats .obeya-row").filter({ hasText: "Search box" }).first().click();
    const chat = await till(async () => p.url(), (u) => u.endsWith("/c/" + CID));
    await settle();
    check(`${vp.name}: opening a chat names it in the address`, chat.endsWith("/c/" + CID));
    await p.goBack();
    const home = async () => p.url() === start && (await count(p, ".obeya-hello h1")) === 1;
    check(`${vp.name}: back returns to the new chat`, await till(home));
    await p.goForward();
    const again = async () => p.url() === chat && (await shown(p)).includes("Search box for tickets");
    check(`${vp.name}: forward returns to the chat`, await till(again));
    await p.goto(base + "/t/431"); await settle();
    const t = p.url();
    await p.click(".obeya-topic-open");
    const sheet = async () => (await count(p, "dialog#obeya-sheet[open]")) === 1 && p.url().includes("view=ticket");
    check(`${vp.name}: the chat's head opens the ticket view`, await till(sheet));
    await p.goBack();
    const closed = async () => (await count(p, "dialog[open]")) === 0 && p.url() === t;
    check(`${vp.name}: back closes the ticket view`, await till(closed));
  });

  // A release chosen in the ticket view closes it, and the browser gives the
  // focus back to what opened it, as the prototype's dialog does. On a phone
  // the release is under More actions, so it is chosen on the wide screen.
  if (vp.width >= 700) await part(`${vp.name}: a release moved from the ticket view`, async () => {
    const { p, settle } = await open(vp);
    await p.goto(base + "/t/455"); await settle();
    await p.click(".obeya-topic-open");
    const sel = '#obeya-sheet .obeya-sheet-pin select[aria-label="Release of #455"]';
    await till(async () => (await count(p, sel)) === 1);
    await settle();
    const to = await p.evaluate((s) => [...(document.querySelector(s)?.options || [])].find((o) => !o.selected)?.value, sel);
    await p.selectOption(sel, to);
    const closed = async () => (await count(p, "dialog#obeya-sheet[open]")) === 0 && !p.url().includes("view=");
    check(`${vp.name}: a release chosen in the ticket view closes it`, await till(closed));
    const at = await p.evaluate(() => { const e = document.activeElement; return { inside: !!e?.closest("#obeya-sheet"), opener: !!e?.matches(".obeya-topic-open"), what: e ? e.tagName + "." + e.className : "none" }; });
    check(`${vp.name}: the focus is not left in the closed view (${at.what})`, !at.inside);
    check(`${vp.name}: the focus goes back to what opened the view (${at.what})`, at.opener);
  });

  // The browser holds a command's name to the form's pattern, which it reads
  // with the v flag; jsdom reads it with u, so only a browser shows this.
  await part(`${vp.name}: the Commands form refuses a bad name`, async () => {
    const { p, settle } = await open(vp);
    await p.goto(base + "/?view=commands"); await settle();
    const name = p.locator('.obeya-cmd-form input[aria-label="Command name"]');
    await name.fill("Weekly");
    await p.locator('.obeya-cmd-form textarea[aria-label="What the command does"]').fill("Sum up the week");
    /** @type {string[]} */
    const sent = [];
    p.on("request", (r) => { if (r.method() !== "GET") sent.push(r.method() + " " + new URL(r.url()).pathname); });
    await p.locator(".obeya-cmd-form button[type=submit]").click();
    await settle();
    const bad = await name.evaluate((e) => ({ pattern: /** @type {HTMLInputElement} */ (e).validity.patternMismatch, shown: e.matches(":invalid") }));
    check(`${vp.name}: the form refuses Weekly as a name (${JSON.stringify(bad)})`, bad.pattern && bad.shown);
    check(`${vp.name}: a refused name sends nothing (${sent.join("; ")})`, !sent.length);
    await name.fill("stand-up");
    const good = await name.evaluate((e) => /** @type {HTMLInputElement} */ (e).validity.valid);
    check(`${vp.name}: the form takes stand-up as a name`, good);
  });
}

await browser.close();
console.log(fails.length ? fails.length + " failed" : "all passed");
process.exit(fails.length ? 1 : 0);
