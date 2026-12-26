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
    fill: async (r) => (await more(r, "Close ticket"), await r.press("form.obeya-close-form input[value=not_planned]"), await r.press("form.obeya-close-form textarea"), await r.type("Not this year")),
    go: ["form.obeya-close-form button", "Close #443"],
    // The form asks first; the question's own press is the send.
    then: ["#obeya-confirm button", "Close #443"],
    asks: [["POST", T443 + "act", { kind: "close", reason: "not_planned", of: null, note: "Not this year" }]],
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
      await more(r, "Debug output");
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

/** Presses what the row of the ticket's chat keeps under More actions. */
async function more(r, text) {
  await ticket(r);
  // The row is drawn anew while the room still reads, and its menu is shut then.
  await r.until(text, async () => {
    await r.press("#obeya-presses .obeya-more-btn");
    await sleep(100);
    return r.run(FIND, ".obeya-more-item", text);
  });
  await r.press(".obeya-more-item", text);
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

/** Opens the room in `frame`, runs `fn` on it, and holds that the page is where it was. */
async function inRoom(frame, size, fn) {
  const { url, asked, quiet } = world.room(frame);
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
    until,
    see: at,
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
      assert.deepEqual(await r.asked(), form.asks);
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

  // Held sideways: upright, the list of chats leaves the message box no width in the built room.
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

test("the prototype sends a message once, and stays where it is", { timeout: 60000 }, async () => {
  const page = await browser.open(world.host + "/prototype");
  try {
    for (const end = Date.now() + 15000; Date.now() < end && !(await page.top(() => !!document.getElementById("obeya-box") && !document.querySelector(".obeya-skel-wrap"))); ) await sleep(50);
    await page.top(() => (document.querySelector("dialog[open]")?.close(), document.getElementById("obeya-box").focus()));
    await page.type("Once from the prototype");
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
