// The browsers the laws of the room's forms are run in, behind one small
// interface: a page of a given size, the person's mouse, finger and keys, a
// look into the room's frame, and a picture. Two ways to drive one: chromium
// over its own debugging pipe, by node alone, which the gate runs; and any
// engine through a playwright-core that is on the machine already. Nothing is
// fetched, and what is missing is an error, never a skip. Not a test of its own.
import { spawn } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { createRequire } from "node:module";
import { homedir, tmpdir } from "node:os";
import { join, resolve } from "node:path";

const ENGINES = ["chromium", "firefox", "webkit"];
/** Where industry's gate keeps the browser it fetched. The room job of check.yml names its own by OBEYA_TEST_BROWSER. */
const KEPT = ".cache/tehas-industry-browser/157.0.8103.50/chrome-headless-shell-linux64/chrome-headless-shell";
const KEYS = { Enter: 13, Tab: 9, " ": 32, Escape: 27 };
export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/** The settings, read once; what is wrong with them is said at once. */
export function settings(env = process.env) {
  const engine = env.OBEYA_FORMS_ENGINE || "chromium";
  if (!ENGINES.includes(engine)) throw new Error(`OBEYA_FORMS_ENGINE is "${engine}": it must be one of ${ENGINES.join(", ")}`);
  const driver = env.OBEYA_FORMS_DRIVER || "";
  if (!driver && engine !== "chromium") throw new Error(`OBEYA_FORMS_DRIVER must name the folder of playwright-core: ${engine} is driven by it alone`);
  if (driver && !existsSync(join(driver, "package.json"))) throw new Error(`OBEYA_FORMS_DRIVER is "${driver}": there is no playwright-core in it`);
  const named = env.OBEYA_TEST_BROWSER;
  if (named && !existsSync(named)) throw new Error(`OBEYA_TEST_BROWSER is "${named}": there is no browser there`);
  const program = named || (!driver && existsSync(join(homedir(), KEPT)) ? join(homedir(), KEPT) : undefined);
  if (!driver && !program) throw new Error("there is no browser to run the room's forms in: OBEYA_TEST_BROWSER must name a Chrome or Chromium");
  return { engine, driver, program, room: env.OBEYA_FORMS_ROOM || undefined };
}

/** @param {ReturnType<typeof settings>} s */
export const launch = (s) => (s.driver ? byPlaywright(s) : byPipe(s));

/** The text of a call of `fn` in the page. */
const call = (fn, args) => `(${fn})(...${JSON.stringify(args)})`;

async function byPlaywright({ engine, driver, program }) {
  const lib = createRequire(import.meta.url)(resolve(driver));
  const browser = await lib[engine].launch({ executablePath: program });
  return {
    name: `${engine} ${browser.version()}, by playwright-core ${JSON.parse(readFileSync(join(driver, "package.json"), "utf8")).version}`,
    async open(url, { width = 1280, height = 900, touch = false } = {}) {
      const context = await browser.newContext({ viewport: { width, height }, hasTouch: touch });
      const page = await context.newPage();
      await page.goto(url);
      const inside = () => page.frames().find((f) => f.parentFrame() === page.mainFrame());
      return {
        top: (fn, ...args) => page.evaluate(call(fn, args)),
        run: async (fn, ...args) => inside()?.evaluate(call(fn, args)),
        click: (x, y, count = 1) => page.mouse.click(x, y, { clickCount: count }),
        tap: (x, y) => page.touchscreen.tap(x, y),
        key: (key, shift = false) => page.keyboard.press((shift ? "Shift+" : "") + (key === " " ? "Space" : key)),
        text: (text) => page.keyboard.type(text),
        size: (width, height) => page.setViewportSize({ width, height }),
        compose: null,
        picture: async () => (await page.screenshot()).toString("base64"),
        close: () => context.close(),
      };
    },
    close: () => browser.close(),
  };
}

async function byPipe({ program }) {
  const home = mkdtempSync(join(tmpdir(), "obeya-forms-"));
  // Over a pipe, not a port of the machine: the browser ends when this process does, however that ends.
  const child = spawn(program, ["--headless", "--no-sandbox", "--disable-gpu", "--no-first-run", "--disable-background-networking", "--disable-component-update", "--remote-debugging-pipe", "--user-data-dir=" + home, "about:blank"], { stdio: ["ignore", "ignore", "pipe", "pipe", "pipe"] });
  const clean = () => {
    child.kill("SIGKILL");
    rmSync(home, { recursive: true, force: true, maxRetries: 5 });
  };
  process.once("exit", clean);
  let said = "";
  child.stderr.on("data", (b) => (said = (said + b).slice(-500)));
  let n = 0;
  let over = null;
  const waiting = new Map();
  const hearers = new Set();
  /** What is still waited for fails with what the browser said last. */
  const gone = new Promise((done) => {
    const end = (why) => {
      over ??= new Error(`the browser ended (${why}): ${said}`);
      for (const w of waiting.values()) w.no(over);
      waiting.clear();
      done();
    };
    child.on("error", (e) => end(e.message));
    child.on("exit", (code, signal) => end(code ?? signal));
  });
  child.stdio[3].on("error", () => {});
  const send = (method, params = {}, sessionId) => new Promise((ok, no) => {
    if (over) return no(over);
    waiting.set(++n, { ok, no, method });
    child.stdio[3].write(JSON.stringify({ id: n, method, params, sessionId }) + "\0");
  });
  const read = (text) => {
    const m = JSON.parse(text);
    if (!m.id) return hearers.forEach((h) => h(m));
    const w = waiting.get(m.id);
    waiting.delete(m.id);
    if (m.error) w?.no(new Error(w.method + ": " + m.error.message));
    else w?.ok(m.result);
  };
  let rest = Buffer.alloc(0);
  child.stdio[4].on("data", (b) => {
    rest = Buffer.concat([rest, b]);
    for (let at; (at = rest.indexOf(0)) >= 0; rest = rest.subarray(at + 1)) read(rest.subarray(0, at).toString("utf8"));
  });
  const { product } = await send("Browser.getVersion");
  return {
    name: product + ", by node alone",
    async open(url, { width = 1280, height = 900, touch = false } = {}) {
      const { browserContextId } = await send("Target.createBrowserContext");
      const { targetId } = await send("Target.createTarget", { url: "about:blank", browserContextId });
      const { sessionId } = await send("Target.attachToTarget", { targetId, flatten: true });
      /** The worlds of the page's frames, whichever process each is in. */
      const worlds = new Map();
      const sessions = new Set([sessionId]);
      const ready = async (s) => {
        await send("Runtime.enable", {}, s);
        await send("Target.setAutoAttach", { autoAttach: true, waitForDebuggerOnStart: true, flatten: true }, s);
        await send("Runtime.runIfWaitingForDebugger", {}, s);
      };
      const hear = (m) => {
        if (!sessions.has(m.sessionId)) return;
        if (m.method === "Target.attachedToTarget") {
          sessions.add(m.params.sessionId);
          ready(m.params.sessionId).catch(() => {});
        } else if (m.method === "Runtime.executionContextCreated" && m.params.context.auxData?.isDefault) worlds.set(m.params.context.uniqueId, { s: m.sessionId, frame: m.params.context.auxData.frameId });
        else if (m.method === "Runtime.executionContextDestroyed") worlds.delete(m.params.executionContextUniqueId);
      };
      hearers.add(hear);
      await ready(sessionId);
      await send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: touch }, sessionId);
      // Pages open side by side: each is the one in front to itself.
      await send("Emulation.setFocusEmulationEnabled", { enabled: true }, sessionId);
      if (touch) await send("Emulation.setTouchEmulationEnabled", { enabled: true }, sessionId);
      await send("Page.enable", {}, sessionId);
      const loaded = new Promise((done) => {
        const once = (m) => m.sessionId === sessionId && m.method === "Page.loadEventFired" && (hearers.delete(once), done());
        hearers.add(once);
      });
      await send("Page.navigate", { url }, sessionId);
      await loaded;
      const evaluate = async (inside, fn, args) => {
        const world = [...worlds].findLast(([, w]) => (w.frame !== targetId) === inside);
        if (!world) return undefined;
        const r = await send("Runtime.evaluate", { expression: call(fn, args), uniqueContextId: world[0], returnByValue: true, awaitPromise: true }, world[1].s);
        if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text);
        return r.result.value;
      };
      const mouse = (type, x, y, clickCount) => send("Input.dispatchMouseEvent", { type, x, y, button: type === "mouseMoved" ? "none" : "left", clickCount }, sessionId);
      return {
        top: (fn, ...args) => evaluate(false, fn, args),
        run: (fn, ...args) => evaluate(true, fn, args),
        async click(x, y, count = 1) {
          await mouse("mouseMoved", x, y, 0);
          for (let i = 1; i <= count; i++) {
            await mouse("mousePressed", x, y, i);
            await mouse("mouseReleased", x, y, i);
          }
        },
        async tap(x, y) {
          await send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ x, y }] }, sessionId);
          await send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] }, sessionId);
        },
        async key(key, shift = false) {
          const k = { key, code: key === " " ? "Space" : key, windowsVirtualKeyCode: KEYS[key], modifiers: shift ? 8 : 0 };
          const text = key === "Enter" ? "\r" : key === " " ? " " : undefined;
          await send("Input.dispatchKeyEvent", { type: text ? "keyDown" : "rawKeyDown", text, ...k }, sessionId);
          await send("Input.dispatchKeyEvent", { type: "keyUp", ...k }, sessionId);
        },
        text: (text) => send("Input.insertText", { text }, sessionId),
        size: (width, height) => send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: touch }, sessionId),
        /** A word under composition, as an input method leaves it: Enter then ends the word. */
        compose: (text) => send("Input.imeSetComposition", { text, selectionStart: text.length, selectionEnd: text.length }, sessionId),
        picture: async () => (await send("Page.captureScreenshot", { format: "png" }, sessionId)).data,
        async close() {
          hearers.delete(hear);
          await send("Target.disposeBrowserContext", { browserContextId });
        },
      };
    },
    async close() {
      send("Browser.close").catch(() => {});
      await Promise.race([gone, sleep(5000)]);
      clean();
    },
  };
}
