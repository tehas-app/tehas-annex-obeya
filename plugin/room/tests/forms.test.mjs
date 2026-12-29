// The laws of the room's forms: what a person writes reaches the annex once,
// in a real browser, in the frame that each host shows the room in. There
// some browsers drop a form's submission before its `submit` event (Chrome
// does) and others give the event out, so the same presses are made in frames
// that forbid forms and in frames that allow them, and each sends once.
//
// npm test runs them in the Chrome that industry's gate keeps under
// ~/.cache, or the one OBEYA_TEST_BROWSER names. They run in another engine
// with three settings, after `npm run build`, in plugin/room:
//   OBEYA_FORMS_ENGINE  chromium (as set), firefox or webkit
//   OBEYA_FORMS_DRIVER  the folder of a playwright-core whose browsers are
//                       installed; unset, chromium is driven by node alone
//   OBEYA_FORMS_ROOM    the address of a served room's index.html; unset, the
//                       built one is served here, under each host's policy.
//                       It must let a page of 127.0.0.1 frame it
//
//   OBEYA_FORMS_ENGINE=chromium OBEYA_FORMS_DRIVER=/path/to/playwright-core node --test tests/forms.test.mjs
//   OBEYA_FORMS_ENGINE=firefox OBEYA_FORMS_DRIVER=/path/to/playwright-core node --test tests/forms.test.mjs
//   OBEYA_FORMS_ENGINE=webkit OBEYA_FORMS_DRIVER=/path/to/playwright-core node --test tests/forms.test.mjs
//
// Nothing is fetched. A setting that is wrong, a browser that is not there
// and a room that does not answer fail; no law here is ever skipped.
import { readFileSync, readdirSync } from "node:fs";
import test, { after, before, describe } from "node:test";
import assert from "node:assert/strict";
import { launch, settings, sleep } from "./forms-browser.mjs";
import { FRAMES, VIEW_OF_443, serveWorld } from "./forms-world.mjs";

const SRC = new URL("../src/view/", import.meta.url);
const T443 = "f/acme-web/t/443/";
const CHAT = "f/acme-web/chats/tk443aaaa/say";

/** Each form of the room: the file that draws it, how a person fills it and sends it, and what the annex is then asked. */
const FORMS = {
  "a chat message": {
    file: "composer.ts",
    fill: async (r) => (await ticket(r), await r.press("#obeya-box"), await r.type("How far is it?")),
    go: [".obeya-send"],
    asks: [["POST", CHAT, { text: "How far is it?", files: [], version: 1 }]],
  },
  "the hold's reason": {
    file: "acts.ts",
    fill: async (r) => (await ticket(r), await r.press("#obeya-presses .obeya-btn", "Hold"), await r.press("form.obeya-hold-form input"), await r.type("Waiting on the design")),
    go: ["form.obeya-hold-form button", "Hold"],
    line: true,
    asks: [["POST", T443 + "act", { kind: "hold", reason: "Waiting on the design" }]],
  },
  "the reply to the planner": {
    file: "blueprint.ts",
    fill: async (r) => {
      await ticket(r);
      // No row of the room asks for this press yet: it is asked for here by its seam, and put on the page.
      await r.run((view) => {
        const detail = { n: 443, view, presses: [] };
        document.dispatchEvent(new CustomEvent("room:question-presses", { detail }));
        document.querySelector(".obeya-below").prepend(...detail.presses);
      }, VIEW_OF_443);
      await r.press(".obeya-below button", "Reply to the planner");
      await r.press("form.obeya-reply-form textarea");
      await r.type("Show the name");
    },
    go: ["form.obeya-reply-form button", "Send the reply"],
    asks: [["POST", T443 + "act", { kind: "reply", text: "Show the name" }]],
  },
  "a close": {
    file: "close.ts",
    fill: async (r) => (await more(r, "Close ticket", "#obeya-closing"), await r.press("form.obeya-close-form input[value=not_planned]"), await r.press("form.obeya-close-form textarea"), await r.type("Not this year")),
    go: ["form.obeya-close-form button", "Close #443"],
    // The form asks first; the question's own press is the send.
    then: ["#obeya-confirm button", "Close #443"],
    asks: [["POST", T443 + "act", { kind: "close", reason: "not_planned", of: null, note: "Not this year" }]],
  },
  "a comment on the ticket": {
    file: "comment.ts",
    fill: async (r) => (await ticket(r), await r.press(".obeya-topic-open"), await r.press("form.obeya-comment-form textarea"), await r.type("Show the name")),
    go: ["form.obeya-comment-form button", "Post the comment"],
    // The name of the press is new each time.
    asks: [["POST", T443 + "comment", { text: "Show the name", answers_ask: false, press: "named" }]],
  },
  "a command": {
    file: "commands.ts",
    fill: async (r) => {
      await r.press("#obeya-box");
      await r.type("/commands ");
      await r.press(".obeya-send");
      await r.press("form.obeya-cmd-form textarea");
      await r.type("How the week went");
      await r.press("form.obeya-cmd-form input:not([type])");
      await r.type("weekly");
    },
    go: ["form.obeya-cmd-form button", "Save command"],
    line: true,
    asks: [["POST", "f/acme-web/commands", { name: "weekly", text: "How the week went", shared: false }]],
  },
  "a report of the debug output": {
    file: "debug.ts",
    fill: async (r) => {
      await more(r, "Debug output", "dialog.obeya-debug");
      await r.press(".obeya-debug-file");
      await r.press("form.obeya-debug-form textarea[name=expected]");
      await r.type("It goes on");
      await r.press("form.obeya-debug-form input[name=title]");
      await r.type("It stopped");
    },
    go: ["form.obeya-debug-form button", "Go on"],
    line: true,
    then: [".obeya-debug-go"],
    asks: [["POST", T443 + "report", { title: "It stopped", expected: "It goes on", instead: "", body: "What happened." }]],
  },
};

/** Opens the ticket's chat from the list of chats. */
async function ticket(r) {
  await r.press("#obeya-chats *", "Ticket page shows who asked");
  await r.see("#obeya-presses .obeya-btn", "Hold");
}

/** Presses what the row of the ticket's chat keeps under More actions, until the dialog `opens` is there. */
async function more(r, text, opens) {
  await ticket(r);
  let presses = 0;
  // The row is drawn anew while the room still reads: its menu is shut then, and a press on its old item is lost.
  await r.until(text, async () => {
    if (await r.run((sel) => !!document.querySelector(sel), opens + "[open]")) return true;
    await r.press("#obeya-presses .obeya-more-btn");
    await sleep(100);
    const at = await r.run(FIND, ".obeya-more-item", text);
    if (at) presses++, await r.click(at.x, at.y);
    await sleep(100);
    return false;
  });
  if (presses > 1) console.log(`"${text}" under More actions took ${presses} presses until its dialog was open`);
}

let world;
let browser;
const set = settings();
before(async () => {
  if (set.room) {
    const there = await fetch(set.room).catch((e) => ({ ok: false, status: e.cause?.message ?? e.message }));
    if (!there.ok) throw new Error(`OBEYA_FORMS_ROOM is "${set.room}": the room does not answer there (${there.status})`);
  }
  world = await serveWorld(set.room);
  browser = await launch(set);
  console.log("the room's forms are run in " + browser.name);
});
after(async () => {
  await browser?.close();
  world?.close();
});

/** Finds what a person would press: seen, and not covered. Runs in the page. */
const FIND = (sel, text) => {
  const e = [...document.querySelectorAll(sel)].findLast((x) => (!text || x.textContent.trim() === text) && x.getClientRects().length);
  if (!e) return null;
  e.scrollIntoView({ block: "nearest" });
  const b = e.getBoundingClientRect();
  // Its middle, or where else it is not under something, as a small field on a phone can be.
  for (const i of [0.5, 0.25, 0.75, 0.1, 0.9]) {
    for (const j of [0.5, 0.25, 0.75, 0.1, 0.9]) {
      const [x, y] = [b.x + b.width * i, b.y + b.height * j];
      if (e.contains(document.elementFromPoint(x, y))) return { x, y };
    }
  }
  return null;
};

/** Opens the room in `frame`, runs `fn` on it, and holds that the page is where it was. `needs` is what needs the person, `place` the fragment on the frame's address. */
async function inRoom(frame, size, fn, needs = [], place = "") {
  const { url, asked, kept, quiet } = world.room(frame, place);
  kept.needs = needs;
  const page = await browser.open(url, size);
  const until = async (what, f, ms = 15000) => {
    for (const end = Date.now() + ms; Date.now() < end; await sleep(40)) {
      const v = await f().catch(() => null);
      if (v) return v;
    }
    throw new Error("in " + frame + ", did not come: " + what);
  };
  // A person presses what stands still: the room has read what it reads, and the place is the same at two looks.
  const at = (sel, text) => until(sel + (text ? ` "${text}"` : ""), async () => {
    if (quiet() < 200) return null;
    const a = await page.run(FIND, sel, text);
    await sleep(40);
    const b = await page.run(FIND, sel, text);
    return a && b && a.x === b.x && a.y === b.y ? b : null;
  });
  const r = {
    ...page,
    kept,
    until,
    see: at,
    /** As a person does: Enter alone would send what stands before a line's end. */
    async type(text) {
      for (const [i, line] of text.split("\n").entries()) {
        if (i) await page.key("Enter", true);
        if (line) await page.text(line);
      }
    },
    async press(sel, text, count) {
      const { x, y } = await at(sel, text);
      if (!size?.touch) return page.click(x, y, count);
      await page.tap(x, y);
      // Two touches close together in time and place are one double tap to a browser.
      await sleep(400);
    },
    /** The asks once `n` came, and a while after, in which another would have come. */
    async asked(n = 1) {
      await until("a send", async () => asked.length >= n, 4000).catch((e) => assert.fail(e.message + "; the annex was asked " + JSON.stringify(asked)));
      await sleep(450);
      return asked;
    },
    async none() {
      await sleep(450);
      assert.deepEqual(asked, []);
    },
  };
  try {
    await until("the room itself: its page did not load, or it did not start", () => page.run(() => document.body.dataset.obeyaLogin && !document.body.hasAttribute("aria-busy")));
    // A browser drops what is pressed before it has drawn the page once, and on a busy machine that took 2.9 to 3.7 s.
    // WebKit says of a frame like this one that it tells nothing of its drawings: there is nothing to wait for then.
    await until("the page's first drawing", () => page.run(() => !PerformanceObserver.supportedEntryTypes.includes("paint") || performance.getEntriesByName("first-contentful-paint").length > 0));
    const where = await page.run(() => document.URL);
    await page.run(() => ((window.gone = 0), addEventListener("pagehide", () => window.gone++)));
    await fn(r);
    assert.equal(await page.run(() => window.gone), 0, "the page left");
    assert.equal((await page.run(() => document.URL)).split(/[?#]/)[0], where.split(/[?#]/)[0]);
    assert.equal(await page.top(() => location.pathname), "/host");
  } finally {
    await page.close();
  }
}

test("every form of the room goes through the one way to send, and each has its law here", () => {
  const files = readdirSync(SRC).filter((f) => /\.(ts|html)$/.test(f));
  const count = (f, re) => (readFileSync(new URL(f, SRC), "utf8").replace(/^\s*(\/\/|\*|\/\*).*$/gm, "").match(re) ?? []).length;
  const made = files.flatMap((f) => Array(count(f, /<form\b|el\((d, )?"form"|createElement\("form"/g)).fill(f === "index.html" ? "composer.ts" : f));
  const heard = files.filter((f) => f !== "forms.ts").flatMap((f) => Array(count(f, /\bonSubmit\(/g)).fill(f));
  const laws = Object.values(FORMS).map((x) => x.file).sort();
  assert.deepEqual(made.sort(), laws, "the forms that are drawn");
  assert.deepEqual(heard.sort(), laws, "the forms that are heard through onSubmit");
  for (const f of files.filter((f) => f !== "forms.ts")) assert.equal(count(f, /["'`]submit["'`]\s*,|requestSubmit|\.submit\(|onsubmit/g), 0, f + " sends or hears a form by a way of its own");
});

// Each law has a room and a browser's profile of its own, so some run side by side.
for (const [frame, { sandbox }] of Object.entries(FRAMES)) describe("in " + frame, { concurrency: 4 }, () => {
  const law = (name, fn) => test(name + ", in " + frame, { timeout: 120000 }, fn);

  law("the frame is the host's", () => inRoom(frame, {}, async (r) => {
    const said = await r.top(() => document.querySelector("iframe").getAttribute("sandbox"));
    assert.equal(said, sandbox === undefined ? "allow-scripts" : sandbox);
  }));

  law("no button is shown that does nothing", () => inRoom(frame, {}, async (r) => {
    const items = () => {
      const pop = document.getElementById("obeya-user-pop");
      if (pop.hidden) document.getElementById("obeya-user").click();
      return [...pop.querySelectorAll(".obeya-up-item")].map((b) => b.textContent);
    };
    const menu = await r.until("the account menu", () => r.run(items).then((s) => s.length && s));
    assert.deepEqual(menu, ["Commands…", "Take the tour", "Clear my history…"]);
    const heights = () => ["obeya-box", "obeya-rooms", "obeya-clip"].map((id) => document.getElementById(id).offsetHeight);
    const [box, rooms, clip] = await r.run(heights);
    assert.ok(box > 0, "the message box is drawn");
    assert.deepEqual([rooms, clip], [0, 0], "Rooms, and the button for files");
    await r.none();
  }));
  // The fragment is the host's word for where the room opens (D52).
  const shows = () => ({ hash: location.hash, sheet: document.getElementById("obeya-sheet").open, title: document.getElementById("obeya-sheet-title")?.textContent ?? "", hello: !!document.querySelector(".obeya-hello") });
  for (const place of ["", "#/"]) {
    law(`the room opens at its front, at "${place}"`, () => inRoom(frame, {}, async (r) => {
      const got = await r.until("the front", () => r.run(shows).then((s) => s.hello && s));
      assert.equal(got.sheet, false);
      await r.none();
    }, [], place));
  }

  law("the room opens at one ticket", () => inRoom(frame, {}, async (r) => {
    const got = await r.until("the ticket", () => r.run(shows).then((s) => s.sheet && s.title && s));
    assert.match(got.title, /#443.*Ticket page shows who asked/);
    assert.equal(got.hash, "#/t/443?view=ticket", "the address names it, so a reload of the frame lands there");
    await r.none();
  }, [], "#/t/443?view=ticket"));

  law("the room opens at the milestones", () => inRoom(frame, {}, async (r) => {
    const got = await r.until("the milestones", () => r.run(shows).then((s) => s.sheet && s.title && s));
    assert.equal(got.title, "Milestones");
    assert.equal(got.hash, "#/?view=milestones");
    await r.none();
  }, [], "#/?view=milestones"));

  for (const [name, form] of Object.entries(FORMS)) {
    /** Fills the form, sends it by `how`, and holds what the annex was asked. */
    const once = (how, size = {}) => inRoom(frame, size, async (r) => {
      await form.fill(r);
      await how(r);
      if (form.then) {
        // The question is read first: nothing is asked of the annex until it is answered.
        await r.see(...form.then);
        await r.none();
        await sleep(150);
        await r.press(...form.then);
      }
      const asked = (await r.asked()).map(([method, path, body]) => [method, path, /^[0-9a-f]{32}$/.test(body?.press) ? { ...body, press: "named" } : body]);
      assert.deepEqual(asked, form.asks);
    });
    law(name + " is sent once by the mouse", () => once((r) => r.press(...form.go)));
    law(name + " is sent once by a double press", () => once((r) => r.press(form.go[0], form.go[1], 2)));
    for (const key of ["Enter", " "]) {
      law(`${name} is sent once by the keyboard on its button (${key === " " ? "Space" : key})`, () => once(async (r) => {
        const on = () => r.run((sel, text) => document.activeElement.matches(sel) && (!text || document.activeElement.textContent === text), ...form.go);
        for (let i = 0; i < 8 && !(await on()); i++) await r.key("Tab");
        assert.ok(await on(), "Tab does not reach the button");
        await r.key(key);
      }));
    }
    if (form.line) {
      law(name + " is sent once by Enter in its line, with a press right after", () => once(async (r) => {
        const { x, y } = await r.see(...form.go);
        await r.key("Enter");
        // A form that asks something first has gone by then: its place is not pressed.
        if (!form.then) await r.click(x, y);
      }));
    }
  }

  law("Enter twice in a form that asks first sends nothing", () => inRoom(frame, {}, async (r) => {
    await FORMS["a report of the debug output"].fill(r);
    await r.key("Enter");
    await r.key("Enter");
    await r.none();
  }));

  law("two quick taps on a form that asks first send nothing, and the question stands", () => inRoom(frame, { width: 1024, height: 768, touch: true }, async (r) => {
    const form = FORMS["a report of the debug output"];
    await form.fill(r);
    const { x, y } = await r.see(...form.go);
    await r.tap(x, y);
    await sleep(60);
    const go = await r.run((sel) => { const b = document.querySelector(sel).getBoundingClientRect(); return { x: b.x + b.width / 2, y: b.y + b.height / 2 }; }, form.then[0]);
    await r.tap(go.x, go.y);
    await r.none();
    await r.see(...form.then);
  }));

  law("Enter sends the chat's message, and a second Enter and a press right after send no second one", () => inRoom(frame, {}, async (r) => {
    await FORMS["a chat message"].fill(r);
    const { x, y } = await r.see(".obeya-send");
    await r.key("Enter");
    // The message's line moves the button, so the press may miss it: the second Enter does not.
    await r.key("Enter");
    await r.click(x, y);
    assert.deepEqual(await r.asked(), FORMS["a chat message"].asks);
  }));

  law("Shift+Enter is a new line", () => inRoom(frame, {}, async (r) => {
    await ticket(r);
    await r.press("#obeya-box");
    await r.type("One");
    await r.key("Enter", true);
    await r.none();
    await r.type("Two");
    await r.key("Enter");
    assert.deepEqual(await r.asked(), [["POST", CHAT, { text: "One\nTwo", files: [], version: 1 }]]);
  }));

  law("Enter while a word is composed sends nothing", () => inRoom(frame, {}, async (r) => {
    await ticket(r);
    await r.press("#obeya-box");
    if (r.compose) {
      await r.compose("にほん");
      await r.key("Enter");
    } else {
      // This driver has no input method: the key as one would give it.
      await r.type("にほん");
      await r.run(() => document.activeElement.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", isComposing: true, bubbles: true, cancelable: true })));
    }
    await r.none();
  }));

  // Held sideways; upright is below.
  law("a finger sends on a phone", () => inRoom(frame, { width: 844, height: 390, touch: true }, async (r) => {
    await r.press("#obeya-box");
    await r.type("From the train");
    await r.press(".obeya-send");
    assert.deepEqual(await r.asked(2), [["POST", "f/acme-web/chats", {}], ["POST", "f/acme-web/chats/new2aaaaa/say", { text: "From the train", files: [], version: 1 }]]);
  }));

  law("a field that does not pass is told to the person, and nothing is sent", () => inRoom(frame, {}, async (r) => {
    await ticket(r);
    await r.press("#obeya-presses .obeya-btn", "Hold");
    await r.press("form.obeya-hold-form input");
    await r.run(() => {
      window.told = 0;
      document.activeElement.style.caretColor = "transparent";
      document.activeElement.addEventListener("invalid", () => window.told++);
    });
    await sleep(400);
    const quiet = await r.picture();
    await sleep(300);
    assert.equal(await r.picture(), quiet, "the picture is not still");
    await r.key("Enter");
    await sleep(400);
    assert.equal(await r.run(() => window.told), 1);
    // The browser's own bubble shows in the picture. Playwright's pictures of the other engines may be without it.
    if (set.engine === "chromium") assert.notEqual(await r.picture(), quiet, "nothing is shown to the person");
    await r.press("form.obeya-hold-form button", "Hold");
    await r.none();
    assert.ok(await r.run(() => document.activeElement.matches("form.obeya-hold-form input")), "the field is not shown");
    await r.press("form.obeya-hold-form input");
    await r.type("Now with a reason");
    await r.key("Enter");
    assert.deepEqual(await r.asked(), [["POST", T443 + "act", { kind: "hold", reason: "Now with a reason" }]]);
  }));

  law("a command's name outside its pattern is not sent", () => inRoom(frame, {}, async (r) => {
    await FORMS["a command"].fill(r);
    await r.type(" Report");
    await r.press(...FORMS["a command"].go);
    await r.none();
  }));

  law("a form drawn later is sent as the browser itself sends it", async () => {
    // What the browser does by itself where forms are allowed, on a page without the room.
    const bare = await browser.open(world.host + "/bare");
    const own = await plants(bare).finally(() => bare.close());
    assert.deepEqual(own, PLANTED);
    await inRoom(frame, {}, async (r) => assert.deepEqual(await plants(r), PLANTED));
  });
});

// Where things stand: the chat scrolls inside its frame, the bar stays above it and the message box at the foot.
for (const frame of ["industry v2.2.3", "industry v2.3"]) for (const [width, height] of [[390, 780], [1280, 800], [2560, 1300]]) {
  test(`a chat of no, 5 and 80 lines keeps the bar, the message box and its newest line on the screen, at ${width}x${height} in ${frame}`, { timeout: 120000 }, () => inRoom(frame, { width, height }, async (r) => {
    const stands = async (lines) => {
      const at = await r.run(() => {
        const [root, stream] = [document.documentElement, document.getElementById("obeya-stream")];
        const place = (sel) => document.querySelector(sel).getBoundingClientRect().toJSON();
        root.scrollTop = 1e6;
        return { page: root.scrollTop, wide: root.scrollWidth, bar: place(".topbar"), box: place(".obeya-box"), chat: place("#obeya-stream"), beside: getComputedStyle(document.querySelector(".obeya-chat")).marginLeft, left: stream.scrollHeight - stream.clientHeight - stream.scrollTop, more: stream.scrollHeight - stream.clientHeight };
      });
      const say = lines + " lines: " + JSON.stringify(at);
      assert.equal(at.page, 0, "the page scrolls, " + say);
      assert.equal(at.wide, width, "the page is wider than the screen, " + say);
      assert.equal(at.bar.top, 0, "the bar is gone, " + say);
      assert.ok(at.chat.height > 100 && at.box.top >= at.chat.bottom - 1 && at.box.bottom <= height && at.box.top > height / 2, "the message box is not at the foot, " + say);
      assert.equal(at.beside, width === 390 ? "10px" : "12px", "the space beside the chat, " + say);
      assert.ok(at.left < 2, "the newest line is not in sight, " + say);
      if (lines === 80) assert.ok(at.more > 200, "the chat does not scroll, " + say);
    };
    await r.see("#obeya-box");
    await stands(0);
    for (const lines of [5, 80]) {
      await r.press("#obeya-box");
      await r.type(Array.from({ length: lines }, (_, n) => "Line " + n).join("\n"));
      await r.press(".obeya-send");
      await r.until("the message in the chat", () => r.run((last) => [...document.querySelectorAll("#obeya-stream .obeya-me")].some((e) => e.textContent.includes(last)), "Line " + (lines - 1)));
      await r.until("the message box free again", () => r.run(() => document.getElementById("obeya-box").value === "" && !document.querySelector(".obeya-send").disabled));
      await sleep(300);
      await stands(lines);
    }
  }));
}

// Who reads back in a chat stays there, whatever the room reads and draws meanwhile.
for (const [width, height] of [[390, 780], [1280, 800]]) {
  test(`who reads back stays at the line they read while the helper works, at ${width}x${height} in industry v2.3`, { timeout: 120000 }, () => inRoom("industry v2.3", { width, height }, async (r) => {
    const at = () => r.run(() => { const s = document.getElementById("obeya-stream"); return { top: Math.round(s.scrollTop), left: Math.round(s.scrollHeight - s.clientHeight - s.scrollTop), busy: !document.getElementById("obeya-thinking").hidden }; });
    const reads = async (n) => { const from = r.kept.reads; await r.until(n + " more reads", async () => r.kept.reads >= from + n); await sleep(100); };
    r.kept.busy = true;
    await r.press("#obeya-box");
    await r.type(Array.from({ length: 80 }, (_, n) => "Line " + n).join("\n"));
    await r.press(".obeya-send");
    await r.until("the helper at work", async () => (await at()).busy && r.kept.lines.length === 1);
    await reads(2);
    assert.ok((await at()).left < 2, "the newest line is not in sight while the helper works: " + JSON.stringify(await at()));
    await r.run(() => { document.getElementById("obeya-stream").scrollTop = 40; });
    await reads(3);
    assert.deepEqual(await at(), { ...(await at()), top: 40, busy: true }, "the chat left the line that was read");
    // A browser tells of a scroll with its next drawing: an answer can be drawn before that.
    await r.run(() => { document.getElementById("obeya-stream").scrollTop = 1e6; });
    await reads(2);
    await r.run(() => { const s = document.getElementById("obeya-stream"); s.addEventListener("scroll", window.untold = (e) => e.stopImmediatePropagation(), true); s.scrollTop = 40; });
    await reads(3);
    assert.equal((await at()).top, 40, "an answer that came before the scroll was told took the reader away");
    await r.run(() => { const s = document.getElementById("obeya-stream"); s.removeEventListener("scroll", window.untold, true); });
    // An answer moves nobody who reads back, and goes on in sight of who is at the end.
    const says = async (seq, text, last = text) => {
      r.kept.lines.push({ seq, at: 1798271692999, who: "assistant", text });
      await r.until("the answer", () => r.run((last) => document.getElementById("obeya-stream").textContent.includes(last), last));
      await sleep(100);
    };
    await says(900, "It is halfway.");
    assert.equal((await at()).top, 40, "an answer took the reader away");
    await r.run(() => { document.getElementById("obeya-stream").scrollTop = 1e6; });
    await sleep(100);
    await says(901, Array.from({ length: 9 }, (_, n) => "Step " + n).join("\n\n"), "Step 8");
    assert.ok((await at()).left < 2, "the answer is not in sight: " + JSON.stringify(await at()));
    // The person's own line shows, wherever they were.
    await r.run(() => { document.getElementById("obeya-stream").scrollTop = 40; });
    await sleep(100);
    await r.press("#obeya-box");
    await r.type("And now?");
    await r.press(".obeya-send");
    await r.until("the person's line", async () => r.kept.lines.length === 4);
    await reads(2);
    assert.ok((await at()).left < 2, "the person's own line is not in sight: " + JSON.stringify(await at()));
    // And once the helper is done, reading back is as before.
    r.kept.busy = false;
    await r.until("the helper done", async () => !(await at()).busy);
    await r.run(() => { document.getElementById("obeya-stream").scrollTop = 40; });
    await sleep(300);
    assert.equal((await at()).top, 40);
  }));
}

// One rule: who stands at the end sees the new end, who reads back stays, whatever changes a height,
// and also when the browser has not told of the person's scroll yet.
for (const [width, height] of [[390, 780], [1280, 800]]) {
  test(`whatever changes a height in a chat, its end stays in sight and who reads back stays, at ${width}x${height} in industry v2.3`, { timeout: 240000 }, () => inRoom("industry v2.3", { width, height }, async (r) => {
    const ANSWER = "It is halfway.";
    for (let seq = 1; seq <= 40; seq++) r.kept.lines.push({ seq, at: 1798271692634 + seq, who: seq % 2 ? "person" : "assistant", text: "Line " + seq });
    r.kept.lines.push({ seq: 41, at: 1798271692999, who: "assistant", text: ANSWER });
    r.kept.busy = true;
    if (width < 900) await r.press("#obeya-side-toggle");
    await ticket(r);
    const at = () => r.run(() => { const s = document.getElementById("obeya-stream"); return { top: Math.round(s.scrollTop), left: Math.round(s.scrollHeight - s.clientHeight - s.scrollTop), all: s.scrollHeight, high: s.clientHeight, /** Where a line stands in the chat's frame. */ read: Math.round(s.querySelector('[data-obeya-seq="38"]').getBoundingClientRect().top - s.getBoundingClientRect().top) }; });
    const drawn = (text) => r.until("the answer: " + text.slice(-10), () => r.run((text) => [...document.querySelectorAll("#obeya-stream .obeya-msg")].at(-1).textContent.includes(text), text));
    const box = () => r.run(() => document.getElementById("obeya-box").value);
    const draws = () => r.run(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => done(true)))));
    await drawn(ANSWER);
    const last = r.kept.lines.at(-1);
    /** Each: what changes, and how it is taken back. */
    const CHANGES = {
      "a new line": [async () => { r.kept.lines.push({ ...last, seq: 42, text: "And one more." }); await drawn("And one more."); }, async () => { r.kept.lines.pop(); }],
      "an answer that grows": [async () => { r.kept.lines[40] = { ...last, text: Array.from({ length: 9 }, (_, n) => "Step " + n).join("\n\n") }; await drawn("Step 8"); }, async () => { r.kept.lines[40] = last; }],
      "a message box that grows": [async () => { await r.type("One\nTwo\nThree\nFour\nFive\nSix"); await r.until("six lines in the box", async () => (await box()).endsWith("Six")); }, () => r.run(() => { const b = document.getElementById("obeya-box"); b.value = ""; b.dispatchEvent(new Event("input", { bubbles: true })); })],
      "a fold that opens": [() => r.run(() => { const sheet = new CSSStyleSheet(); sheet.replaceSync('.obeya-inner::after { content: ""; display: block; flex: none; height: 200px }'); document.adoptedStyleSheets = [sheet]; }), () => r.run(() => { document.adoptedStyleSheets = []; })],
      "a window that is turned": [() => r.size(width, height - 160), () => r.size(width, height)],
    };
    for (const told of [true, false]) for (const [what, [change, back]] of Object.entries(CHANGES)) for (const above of [0, 30]) {
      const name = `${what}, ${above ? above + " px above the end" : "at the end"}${told ? "" : ", the scroll not told of yet"}`;
      await r.run(() => document.getElementById("obeya-box").focus());
      await drawn(ANSWER);
      await draws(); // what was taken back
      await r.run((above, told) => {
        const s = document.getElementById("obeya-stream");
        window.untold ??= (e) => e.stopImmediatePropagation();
        s.removeEventListener("scroll", window.untold, true);
        if (!told) s.addEventListener("scroll", window.untold, true);
        s.scrollTop = s.scrollHeight;
        s.scrollTop -= above;
      }, above, told);
      if (told) await draws();
      const was = await at();
      assert.ok(Math.abs(was.left - above) < 2, name + ": the place to begin with " + JSON.stringify(was));
      await change();
      await r.until(name + ": a height that changed", async () => { const now = await at(); return now.all !== was.all || now.high !== was.high; }, 4000);
      if (!above) await r.until(name + ": the end in sight", async () => (await at()).left < 2, 4000);
      await sleep(200);
      const now = await at();
      if (above) assert.equal(now.read, was.read, name + ": who reads back was moved, " + JSON.stringify([was, now]));
      else assert.ok(now.left < 2, name + ": the end is not in sight, " + JSON.stringify([was, now]));
      await back();
    }
  }));
}

// A chat that was there before: its progress and its actions come after its lines, and take their height from them.
for (const [width, height] of [[390, 780], [1280, 800]]) {
  test(`a ticket's long chat opens at its newest line and keeps it while the message box grows, at ${width}x${height} in industry v2.3`, { timeout: 120000 }, () => inRoom("industry v2.3", { width, height }, async (r) => {
    for (let seq = 1; seq <= 40; seq++) r.kept.lines.push({ seq, at: 1798271692634 + seq, who: seq % 2 ? "person" : "assistant", text: "Line " + seq });
    const left = () => r.run(() => { const s = document.getElementById("obeya-stream"); return Math.round(s.scrollHeight - s.clientHeight - s.scrollTop); });
    if (width < 900) await r.press("#obeya-side-toggle");
    await ticket(r);
    await r.until("the chat's lines", () => r.run(() => document.getElementById("obeya-stream").textContent.includes("Line 40")));
    await r.until("the newest line in sight", async () => (await left()) < 2, 4000);
    await sleep(300);
    assert.ok((await left()) < 2, "the newest line did not stay in sight: " + (await left()));
    await r.press("#obeya-box");
    await r.type("One\nTwo\nThree\nFour\nFive\nSix");
    await r.until("the newest line in sight above a message of six lines", async () => (await left()) < 2, 4000);
    await sleep(300);
    assert.ok((await left()) < 2, "the message box took the newest line: " + (await left()));
    // Who reads back is not moved by it.
    await r.run(() => { document.getElementById("obeya-stream").scrollTop = 40; });
    await sleep(100);
    await r.type("\nSeven\nEight");
    await sleep(300);
    assert.equal(await r.run(() => Math.round(document.getElementById("obeya-stream").scrollTop)), 40);
  }));
}

// A window with little height: what does not fit is reached by scrolling the chat's own frame.
for (const [width, height, name] of [[844, 390, "on a phone held sideways"], [740, 360, "on a phone held sideways"], [1280, 520, "in a low window"]]) {
  test(`a ticket's chat shows its newest line, its actions and its last word, ${name} of ${width}x${height} in industry v2.3`, { timeout: 120000 }, () => inRoom("industry v2.3", { width, height, touch: width < 900 }, async (r) => {
    if (width < 900) await r.press("#obeya-side-toggle");
    await r.run(() => { document.getElementById("obeya-side").scrollTop = 1e6; });
    await ticket(r);
    await r.press("#obeya-box");
    await r.type("Line one\nLine two");
    await r.press(".obeya-send");
    await r.asked();
    const sees = (sel) => r.run((sel) => {
      const chat = document.querySelector(".obeya-chat");
      if (getComputedStyle(chat).overflowY !== "auto") return "the frame does not scroll";
      const [e, frame] = [[...document.querySelectorAll(sel)].findLast((x) => x.getClientRects().length), chat.getBoundingClientRect()];
      e.scrollIntoView({ block: "nearest" });
      const b = e.getBoundingClientRect();
      return b.height > 0 && b.top >= frame.top && b.bottom <= frame.bottom && e.contains(document.elementFromPoint(b.x + b.width / 2, b.y + b.height / 2)) ? "seen" : JSON.stringify([b, frame]);
    }, sel);
    for (const sel of [".obeya-topic", "#obeya-stream .obeya-me", "#obeya-box", "#obeya-presses .obeya-btn", ".obeya-hint"]) assert.equal(await sees(sel), "seen", sel);
    assert.ok(await r.run(() => document.getElementById("obeya-stream").clientHeight >= 150), "the lines have no height");
    assert.equal(await r.run(() => ((document.documentElement.scrollTop = 1e6), document.documentElement.scrollTop)), 0, "the page scrolls");
  }));
}

// Where the side is a drawer, its button says how many things need the person.
for (const [width, height] of [[390, 780], [820, 1180]]) {
  test(`the drawer's button says how many things need the person, at ${width}x${height} in industry v2.3`, { timeout: 120000 }, async () => {
    const says = (r) => r.run(() => { const e = document.getElementById("obeya-side-n"); return e.getClientRects().length ? e.textContent : ""; });
    await inRoom("industry v2.3", { width, height }, async (r) => (await r.see("#obeya-side-toggle"), assert.equal(await says(r), "")));
    const needs = [443, 444].map((n) => ({ kind: "ask", n, text: "Waiting on an answer" }));
    await inRoom("industry v2.3", { width, height }, async (r) => (await r.see("#obeya-side-toggle"), assert.equal(await says(r), "2")), needs);
  });
}

// A phone held upright: the side is a drawer, and the chat has the width.
for (const [width, height] of [[390, 844], [360, 640]]) {
  const size = { width, height, touch: true };
  const upright = `, on a phone of ${width}x${height} in industry v2.3`;
  const isOpen = (r) => r.run(() => document.getElementById("obeya-side").getClientRects().length > 0);

  test("a message is written and sent once" + upright, { timeout: 120000 }, () => inRoom("industry v2.3", size, async (r) => {
    await r.press("#obeya-box");
    await r.type("Held upright");
    await r.press(".obeya-send");
    assert.deepEqual(await r.asked(2), [["POST", "f/acme-web/chats", {}], ["POST", "f/acme-web/chats/new2aaaaa/say", { text: "Held upright", files: [], version: 1 }]]);
  }));

  test("the top bar keeps to the screen, with the search and the account menu" + upright, { timeout: 120000 }, () => inRoom("industry v2.3", size, async (r) => {
    const wide = () => r.run(() => document.documentElement.scrollWidth);
    assert.equal(await wide(), width, "the page is wider than the screen");
    assert.deepEqual(await r.run(() => {
      const all = [...document.querySelectorAll(".topbar > button, .topbar > .mark, .obeya-nav > button, #obeya-user")].map((e) => [e.id || "mark", e.getBoundingClientRect()]).sort((a, b) => a[1].left - b[1].left);
      return all.filter(([, b], i) => i && b.left < all[i - 1][1].right).map(([id]) => id);
    }), [], "one lies over another in the bar");
    await r.press("#obeya-user");
    await r.see("#obeya-user-pop button");
    assert.equal(await wide(), width, "the account menu makes the page wider");
    await r.press("#obeya-search-toggle");
    await r.see("#obeya-q");
    assert.ok(await r.run(() => document.activeElement.id === "obeya-q"), "the search's box does not have the cursor");
    assert.equal(await wide(), width, "the search makes the page wider");
    // Left empty, the box folds, and the bar is there again.
    await r.press("#obeya-box");
    await r.see("#obeya-search-toggle");
    await r.press("#obeya-side-toggle");
    await r.press("#obeya-chats *", "Ticket page shows who asked");
    await r.see("#obeya-box");
    assert.equal(await wide(), width, "a ticket's chat is wider than the screen");
  }));

  test("the drawer opens another chat and is shut then" + upright, { timeout: 120000 }, () => inRoom("industry v2.3", size, async (r) => {
    const toggle = "#obeya-side-toggle";
    const row = ["#obeya-chats *", "Ticket page shows who asked"];
    assert.equal(await isOpen(r), false, "the side is open from the start");
    await r.press(toggle);
    assert.equal(await isOpen(r), true, "the button does not open the side");
    await r.key("Escape");
    assert.equal(await isOpen(r), false, "Escape does not shut the side");
    await r.press(toggle);
    await r.press("#obeya-side-scrim");
    assert.equal(await isOpen(r), false, "a press beside the side does not shut it");
    await r.press(toggle);
    await r.press(...row);
    assert.equal(await isOpen(r), false, "the side is open over the chat chosen");
    // The chat on screen, pressed again: the address stays, and the side is shut all the same.
    await r.press(toggle);
    await r.press(...row);
    assert.equal(await isOpen(r), false, "the side is open over the chat that was there");
    await r.press("#obeya-box");
    await r.type("How far is it?");
    await r.press(".obeya-send");
    assert.deepEqual(await r.asked(), FORMS["a chat message"].asks);
  }));
}

test("the prototype sends a message once, and stays where it is", { timeout: 60000 }, async () => {
  const page = await browser.open(world.host + "/prototype");
  try {
    for (const end = Date.now() + 15000; Date.now() < end && !(await page.top(() => !!document.getElementById("obeya-box") && !document.querySelector(".obeya-skel-wrap"))); ) await sleep(50);
    await page.top(() => (document.querySelector("dialog[open]")?.close(), document.getElementById("obeya-box").focus()));
    await page.text("Once from the prototype");
    await page.key("Enter");
    await sleep(1500);
    assert.equal(await page.top(() => [...document.querySelectorAll(".obeya-msg.obeya-me")].filter((x) => x.textContent.includes("Once from the prototype")).length), 1);
    assert.equal(await page.top(() => location.pathname), "/prototype");
  } finally {
    await page.close();
  }
});

/** What each gesture below gives: the form that heard it, and the name and value of its button. */
const PLANTED = {
  "the second button": "two=2",
  "a button outside of the form": "out=o",
  "Enter presses the first button": "one=1",
  "a button that is off": "",
  "a word on a button that is off": "",
  "Enter with the first button off": "",
  "Enter with no button and one line": "none",
  "Enter with no button and two lines": "",
  "a button of type button": "",
  "a required field left empty": "",
  "a button that asks for no check": "any=a",
  "a press that a part took for itself": "",
  "a dialog's own form": "closed with yes",
};

/** Draws each form in the page, makes the gesture on it, and reads what it heard. */
async function plants(page) {
  const at = page.run && (await page.run(() => 1)) ? page.run : page.top;
  const forms = {
    "the second button": ['<form id="p"><button name="one" value="1">1</button><button id="x" name="two" value="2">2</button></form>'],
    "a button outside of the form": ['<form id="p"><input></form><button id="x" form="p" name="out" value="o">o</button>'],
    "Enter presses the first button": ['<form id="p"><input id="x"><input><button name="one" value="1">1</button><button name="two">2</button></form>', "Enter"],
    "a button that is off": ['<form id="p"><fieldset disabled><button id="x"><b>1</b></button></fieldset></form>'],
    "a word on a button that is off": ['<form id="p"><button id="x" disabled><b>1</b></button></form>', "word"],
    "Enter with the first button off": ['<form id="p"><input id="x"><button disabled>1</button><button name="two">2</button></form>', "Enter"],
    "Enter with no button and one line": ['<form id="p"><input id="x"><textarea></textarea></form>', "Enter"],
    "Enter with no button and two lines": ['<form id="p"><input id="x"><input></form>', "Enter"],
    "a button of type button": ['<form id="p"><button id="x" type="button">1</button></form>'],
    "a required field left empty": ['<form id="p"><input required><button id="x">1</button></form>'],
    "a button that asks for no check": ['<form id="p"><input required><button id="x" formnovalidate name="any" value="a">1</button></form>'],
    "a press that a part took for itself": ['<form id="p"><button id="x">1</button></form>', "taken"],
    "a dialog's own form": ['<dialog id="g"><form method="dialog"><button id="x" value="yes">1</button></form></dialog>', "dialog"],
  };
  const got = {};
  for (const [name, [markup, how]] of Object.entries(forms)) {
    const { x, y } = await at((markup, how) => {
      document.getElementById("plant")?.remove();
      const box = document.createElement("div");
      box.id = "plant";
      Object.assign(box.style, { position: "fixed", left: "0", top: "0", zIndex: "99999", background: "white" });
      box.innerHTML = markup;
      document.body.append(box);
      window.heard = [];
      document.getElementById("p")?.addEventListener("submit", (e) => (e.preventDefault(), window.heard.push(e.submitter ? e.submitter.name + "=" + e.submitter.value : "none")));
      const b = document.getElementById("x");
      if (how === "taken") b.addEventListener("click", (e) => e.preventDefault());
      if (how === "dialog") {
        const g = document.getElementById("g");
        g.addEventListener("close", () => window.heard.push("closed with " + g.returnValue));
        g.showModal();
      }
      b.scrollIntoView({ block: "nearest" });
      const r = b.getBoundingClientRect();
      return { x: r.x + r.width / 2, y: r.y + r.height / 2 };
    }, markup, how);
    await page.click(x, y);
    if (how === "Enter") await page.key("Enter");
    // Not every browser keeps such a press from the page, so it is made there.
    if (how === "word") await at(() => document.querySelector("#x b").click());
    await sleep(120);
    got[name] = await at(() => window.heard.join(", "));
  }
  return got;
}
