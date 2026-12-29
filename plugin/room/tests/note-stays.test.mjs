// A note that brings the server's notice stays until the person closes it,
// where they can: in the dialog that is open, as nothing outside of one can
// be pressed or reached by the keyboard. jsdom shuts nothing off outside of a
// dialog, so what is held here is where the note stands, who has the
// keyboard, and what shows once a note is gone.
import test from "node:test";
import assert from "node:assert/strict";
import { openPage, part, windowOr } from "./u8-page.mjs";

const LEFT = "The chat is removed. A safety copy may still hold it until 25 January.";
const ENDED = "The command is no longer shared. A safety copy may still hold it until 25 January.";

/** Lets what waits for the page (its observers, its drawings) run, whatever the clock says. */
const soon = async () => {
  for (let i = 0; i < 3; i++) await new Promise((r) => setImmediate(r));
};

/** The page with its note, its own `toast`, and what the note says now. */
async function page(answers = {}, store = {}) {
  const p = await openPage(answers, store);
  p.d.body.insertAdjacentHTML("beforeend", '<button id="obeya-newchat" type="button">New chat</button><div class="obeya-toast" id="obeya-toast" role="status" hidden></div>');
  const note = p.d.getElementById("obeya-toast");
  const { makeToast } = await part("app");
  const { toast, hush } = makeToast(p.d);
  p.ctx.toast = toast;
  const words = () => (note.hidden ? null : note.firstChild.textContent);
  const press = () => note.querySelector("button");
  return { ...p, note, toast, hush, words, press, sheet: p.d.getElementById("obeya-sheet") };
}

test("a notice stays until it is closed, and any other note passes", async (t) => {
  if (!windowOr(t)) return;
  const { toast, words, press, note } = await page();
  t.mock.timers.enable({ apis: ["setTimeout"] });
  toast("Moved.");
  await soon();
  assert.equal(words(), "Moved.");
  assert.equal(press(), null);
  assert.ok(!note.classList.contains("obeya-stays"));
  t.mock.timers.tick(3500);
  await soon();
  assert.equal(words(), null, "an ordinary note passes");

  let undone = 0;
  toast("Moved.", { label: "Undo", fn: () => undone++ });
  await soon();
  t.mock.timers.tick(5999);
  await soon();
  assert.equal(press().textContent, "Undo");
  press().click();
  await soon();
  assert.deepEqual([undone, words()], [1, null], "its press is heard, and ends it");
  toast("Moved.", { label: "Undo", fn: () => undone++ });
  t.mock.timers.tick(6000);
  await soon();
  assert.equal(words(), null, "one with a press passes too");

  toast(LEFT, "stays");
  t.mock.timers.tick(3_600_000);
  await soon();
  assert.equal(words(), LEFT);
  assert.ok(note.classList.contains("obeya-stays"));
  assert.equal(press().textContent, "Close");
  press().click();
  await soon();
  assert.equal(words(), null);
});

test("a note said over a notice gives way to it, and two notices are closed one by one", async (t) => {
  if (!windowOr(t)) return;
  const { toast, words, press } = await page();
  t.mock.timers.enable({ apis: ["setTimeout"] });
  toast(LEFT, "stays");
  toast("Moved.");
  await soon();
  assert.equal(words(), "Moved.");
  assert.equal(press(), null);
  t.mock.timers.tick(3500);
  await soon();
  assert.equal(words(), LEFT, "it is not swallowed");
  toast(ENDED, "stays");
  toast(ENDED, "stays");
  await soon();
  assert.equal(words(), ENDED);
  press().click();
  await soon();
  assert.equal(words(), LEFT);
  press().click();
  await soon();
  assert.equal(words(), null);
});

test("the standing note shows again behind a notice, and one that ended does not", async (t) => {
  if (!windowOr(t)) return;
  const { toast, words, press } = await page();
  const DOWN = "Industry is out of reach.";
  toast(DOWN, null);
  toast(LEFT, "stays");
  await soon();
  press().click();
  await soon();
  assert.equal(words(), DOWN);
  toast(LEFT, "stays");
  toast("", null);
  await soon();
  assert.equal(words(), LEFT, "what stands ends behind it, and leaves it");
  toast(DOWN, null);
  await soon();
  assert.equal(words(), LEFT);
  press().click();
  await soon();
  assert.equal(words(), DOWN);
});

test("a newer version takes the passing and the standing note away, and leaves a notice until it is closed", async (t) => {
  if (!windowOr(t)) return;
  const { d, toast, hush, words, press } = await page();
  toast("Industry is out of reach.", null);
  toast(LEFT, "stays");
  toast("Moved.");
  await soon();
  hush();
  await soon();
  assert.equal(words(), LEFT);
  press().focus();
  hush();
  await soon();
  assert.equal(d.activeElement, press(), "the keyboard on it is left alone");
  press().click();
  await soon();
  assert.equal(words(), null, "nothing stands behind it");
});

test("a notice said once a newer version is ready is still shown, and no other note is", async (t) => {
  if (!windowOr(t)) return;
  const { toast, hush, words, press } = await page();
  hush();
  toast("Moved.");
  toast("Industry is out of reach.", null);
  await soon();
  assert.equal(words(), null);
  toast(LEFT, "stays");
  toast("Moved.");
  await soon();
  assert.equal(words(), LEFT);
  press().click();
  await soon();
  assert.equal(words(), null);
});

test("a notice stands in the dialog on top, and comes back when that closes or is drawn anew", async (t) => {
  if (!windowOr(t)) return;
  const { d, toast, note, words, sheet } = await page();
  const ask = d.getElementById("obeya-confirm");
  toast(LEFT, "stays");
  await soon();
  assert.equal(note.parentElement, d.body);
  sheet.showModal();
  await soon();
  assert.equal(note.parentElement, sheet, "a sheet opened after it");
  sheet.replaceChildren(d.createElement("p"));
  await soon();
  assert.equal(note.parentElement, sheet, "drawn anew");
  ask.showModal();
  await soon();
  assert.equal(note.parentElement, ask, "a question over the sheet");
  ask.close();
  await soon();
  assert.equal(note.parentElement, sheet);
  sheet.close();
  await soon();
  assert.equal(note.parentElement, d.body);
  assert.equal(words(), LEFT);
  sheet.showModal();
  toast(ENDED, "stays");
  assert.equal(note.parentElement, sheet, "said over an open one");
});

test("the keyboard stays on the note's button as the note moves, and goes back to where it was", async (t) => {
  if (!windowOr(t)) return;
  const { d, toast, press, sheet } = await page();
  sheet.innerHTML = '<button class="obeya-close">x</button><button id="mine">Share</button>';
  sheet.showModal();
  const mine = d.getElementById("mine");
  mine.focus();
  toast(LEFT, "stays");
  await soon();
  assert.equal(d.activeElement, mine, "a note takes no keyboard");
  press().focus();
  sheet.replaceChildren(...[...sheet.children].filter((c) => c.id !== "obeya-toast"));
  await soon();
  assert.equal(d.activeElement, press(), "drawn anew");
  press().click();
  assert.equal(d.activeElement, mine);

  toast(LEFT, "stays");
  await soon();
  press().focus();
  mine.remove();
  press().click();
  assert.equal(d.activeElement, sheet.querySelector(".obeya-close"), "what is gone gives way to the sheet's close");
  toast(LEFT, "stays");
  await soon();
  press().focus();
  toast("Moved.");
  assert.equal(d.activeElement, sheet.querySelector(".obeya-close"), "a note said over it takes the button, not the keyboard");
  sheet.close();
  d.activeElement.blur();
  toast(ENDED, "stays");
  await soon();
  press().focus();
  press().click();
  assert.equal(d.activeElement.id, "obeya-newchat", "on the page alone");
});

test("the server's words are text, whatever they hold", async (t) => {
  if (!windowOr(t)) return;
  const { toast, words, note } = await page();
  const said = '<img src=x onerror="boom()"> &amp; <b>it</b> is removed.';
  toast(said, "stays");
  await soon();
  assert.equal(words(), said);
  assert.deepEqual([...note.children].map((c) => c.tagName), ["BUTTON"]);
});

test("only an answer with a notice is said to stay", async () => {
  const { staysOf } = await part("text");
  const of = (body) => staysOf({ ok: true, status: 200, body });
  assert.equal(of({ notice: LEFT }), "stays");
  for (const body of [{ removed: true }, { notice: "" }, { notice: 5 }, { error: LEFT }, null]) assert.equal(of(body), undefined);
});

test("a clearing and a chat removed, in the side or at its head, stay with a notice and pass without one", async (t) => {
  if (!windowOr(t)) return;
  const chat = { cid: "k3m9x2a7b", helper: "Apila", title: "Dark mode", kind: "ticket", ticket: null, draft: "none", at: Date.now(), version: 1 };
  const state = { login: "ana", factory: "acme-web", toured: true, readable: true, chats: [chat], pins: [], recent: [], needs: [], commands: [] };
  for (const [body, how] of [[{ notice: LEFT }, "stays"], [{ removed: true }, undefined]]) {
    const p = await openPage({
      "GET /state": { body: state },
      "GET /tickets": { body: { tickets: [] } },
      "GET /chats/k3m9x2a7b": { body: { chat, lines: [], busy: false } },
      "POST /history/clear": { body },
      "DELETE /chats/k3m9x2a7b": { body },
    });
    const said = [];
    p.ctx.toast = (text, as) => said.push([text, as]);
    await (await part("account")).askPurge(p.ctx);
    assert.equal(said.length, 1);
    assert.equal(said[0][1], how);

    p.d.body.insertAdjacentHTML("beforeend", '<div id="obeya-attn"></div><div id="obeya-chats"></div><div id="obeya-topic"></div>');
    p.w.history.replaceState(null, "", "/app/c/k3m9x2a7b");
    (await part("topic")).mountTopic(p.ctx, () => Promise.resolve(null));
    await p.settled(60);
    p.$("#obeya-topic [aria-label='Remove chat']").click();
    await p.settled();
    p.$("#obeya-confirm .obeya-danger").click();
    await p.settled(60);
    assert.equal(said.length, 2);
    assert.equal(said[1][1], how);

    const side = await part("side");
    side.forgetWorld();
    side.mountSide(p.ctx);
    await p.settled(60);
    p.$("#obeya-chats .obeya-x").click();
    await p.settled(60);
    assert.deepEqual(said.slice(2), how ? [[LEFT, how]] : []);
  }
});

test("a removal refused with a notice says it once and stays, and one refused without passes, whatever its words", async (t) => {
  if (!windowOr(t)) return;
  const gone = "This chat is not here. A safety copy may still hold something of yours until 25 January.";
  const chat = { cid: "k3m9x2a7b", helper: "Apila", title: "Dark mode", kind: "ticket", ticket: null, draft: "none", at: Date.now(), version: 1 };
  const state = { login: "ana", factory: "acme-web", toured: true, readable: true, chats: [chat], pins: [], recent: [], needs: [], commands: [] };
  for (const [body, how] of [[{ error: gone, notice: gone }, "stays"], [{ error: gone }, undefined]]) {
    const p = await openPage({
      "GET /state": { body: state },
      "GET /tickets": { body: { tickets: [] } },
      "GET /chats/k3m9x2a7b": { body: { chat, lines: [], busy: false } },
      "DELETE /chats/k3m9x2a7b": { status: 404, body },
    });
    const said = [];
    p.ctx.toast = (text, as) => said.push([text, as]);
    p.d.body.insertAdjacentHTML("beforeend", '<div id="obeya-attn"></div><div id="obeya-chats"></div><div id="obeya-topic"></div>');
    p.w.history.replaceState(null, "", "/app/c/k3m9x2a7b");
    (await part("topic")).mountTopic(p.ctx, () => Promise.resolve(null));
    await p.settled(60);
    p.$("#obeya-topic [aria-label='Remove chat']").click();
    await p.settled();
    p.$("#obeya-confirm .obeya-danger").click();
    await p.settled(60);
    assert.deepEqual(said, [[gone, how]], "at the chat's head");

    const side = await part("side");
    side.forgetWorld();
    side.mountSide(p.ctx);
    await p.settled(60);
    p.$("#obeya-chats .obeya-x").click();
    await p.settled(60);
    assert.deepEqual(said.slice(1), [[gone, how]], "in the side");
  }
});

test("a command's notice stands in the sheet, the keyboard is back on its row, and Done still shuts the sheet", async (t) => {
  if (!windowOr(t)) return;
  let shared = true;
  const p = await page({
    "GET /state": () => ({ body: { login: "ana", chats: [], commands: [{ name: "deploy", text: "Ship it.", by: "ana", shared }] } }),
    "PATCH /commands/deploy": () => ((shared = false), { body: { command: {}, notice: ENDED } }),
  });
  const { d, sheet, note, words } = p;
  d.body.insertAdjacentHTML("beforeend", '<div id="obeya-stream"></div>');
  (await part("chat")).mountChat(p.ctx);
  const commands = await part("commands");
  commands.mountCommands(p.ctx);
  commands.openCommands(d);
  await p.settled(60);
  const button = (text) => [...sheet.querySelectorAll("button")].find((b) => b.textContent === text);
  button("Stop sharing").focus();
  button("Stop sharing").click();
  await p.settled(80);
  assert.equal(words(), ENDED);
  assert.ok(note.classList.contains("obeya-stays"));
  assert.equal(note.parentElement, sheet);
  assert.equal(d.activeElement, button("Share"));
  button("Done").click();
  await p.settled(30);
  assert.equal(sheet.open, false, "the note in it does not hold the sheet open");
  assert.equal(note.parentElement, d.body);
  assert.equal(words(), ENDED);
});

test("a note in the sheet is nobody's drawing: the board that cannot be drawn is said beside it", async (t) => {
  if (!windowOr(t)) return;
  const p = await page();
  p.sheet.showModal();
  p.toast(LEFT, "stays");
  const { clearNoBoard, drawNoBoard } = await part("milestones");
  assert.equal(drawNoBoard(p.ctx, { kind: "none", said: "No releases are planned." }), true);
  assert.ok(p.sheet.contains(p.note));
  clearNoBoard(p.ctx);
  assert.ok(!p.sheet.classList.contains("obeya-wide"));
});

test("a clearing takes the chats out of the side, and one that failed leaves them", async (t) => {
  if (!windowOr(t)) return;
  const older = "Chats from before 26 December 2026 no longer open by themselves. If you miss some, ask whoever runs Obeya.";
  const state = { login: "ana", readable: true, pins: [], recent: [], needs: [] };
  let chats = [{ cid: "k3m9x2a7b", title: "Dark mode", kind: "ticket", ticket: null, at: Date.now() }];
  let up = false;
  const p = await openPage({
    "GET /state": () => ({ body: chats.length ? { ...state, chats } : { ...state, chats, notice: older } }),
    "POST /history/clear": () => {
      if (!up) return { status: 500, body: { error: "The store could not be read." } };
      chats = [];
      return { body: { removed: {} } };
    },
  });
  p.d.body.insertAdjacentHTML("beforeend", '<div id="obeya-attn"></div><div id="obeya-chats"></div>');
  const side = await part("side");
  side.forgetWorld();
  side.mountSide(p.ctx);
  await p.settled(60);
  const { askPurge } = await part("account");
  const row = p.$("#obeya-chats .obeya-row");
  assert.ok(row);
  assert.equal(await askPurge(p.ctx), false);
  await p.settled(60);
  assert.equal(p.$("#obeya-chats .obeya-row"), row, "the list is not even drawn again");
  up = true;
  assert.equal(await askPurge(p.ctx), true);
  await p.settled(60);
  assert.equal(p.$("#obeya-chats .obeya-row"), null);
  assert.equal(p.$("#obeya-chats .obeya-told")?.textContent, older);
});

test("the sentence of an empty list of chats is told, not an aside", async (t) => {
  if (!windowOr(t)) return;
  const words = "Chats from before 26 December 2026 no longer open by themselves. <b>If</b> you miss some, ask whoever runs Obeya.";
  const p = await openPage({ "GET /state": { body: { login: "ana", readable: true, chats: [], pins: [], recent: [], notice: words } } });
  p.d.body.insertAdjacentHTML("beforeend", '<div id="obeya-attn"></div><div id="obeya-chats"></div>');
  const side = await part("side");
  side.forgetWorld();
  side.mountSide(p.ctx);
  await p.settled(60);
  const told = p.$("#obeya-chats .obeya-told");
  assert.equal(told?.textContent, words);
  assert.equal(told.childElementCount, 0);
  assert.ok(p.$("#obeya-attn .obeya-empty"), "another sentence is on the page");
  assert.equal(p.$("#obeya-attn .obeya-told"), null, "and stays an aside");
});

test("the reminder's bell has a bell's size, and a note that stays stands higher than one that passes", async (t) => {
  if (!windowOr(t)) return;
  const { readFile } = await import("node:fs/promises");
  const { d, w, toast, note } = await page();
  for (const name of ["view.css", "lists.css"]) {
    const style = d.createElement("style");
    style.textContent = await readFile(new URL("../src/view/" + name, import.meta.url), "utf8");
    d.head.append(style);
  }
  d.body.insertAdjacentHTML("beforeend", '<button class="obeya-row obeya-remind"><svg class="obeya-bell" viewBox="0 0 20 20"></svg></button>');
  const bell = w.getComputedStyle(d.querySelector(".obeya-bell"));
  assert.deepEqual([bell.width, bell.height], ["18px", "18px"]);
  const bottom = () => parseFloat(w.getComputedStyle(note).bottom);
  toast("Moved.");
  await soon();
  const passing = bottom();
  toast(LEFT, "stays");
  await soon();
  assert.ok(bottom() > passing + 100, bottom() + " over " + passing);
});

test("the button for files, the one for rooms and the page's own foot are shown to nobody", async (t) => {
  if (!windowOr(t)) return;
  const { readFile } = await import("node:fs/promises");
  const read = (name) => readFile(new URL("../src/view/" + name, import.meta.url), "utf8");
  const { d, w } = await page();
  const entry = new w.DOMParser().parseFromString(await read("index.html"), "text/html");
  d.body.append(entry.querySelector(".obeya-box"), entry.querySelector("#obeya-rooms"), entry.querySelector("body > .foot"));
  for (const name of ["view.css", "chat.css"]) {
    const style = d.createElement("style");
    style.textContent = await read(name);
    d.head.append(style);
  }
  const shown = (of) => w.getComputedStyle(d.querySelector(of)).display;
  assert.equal(shown("#obeya-clip"), "none");
  assert.equal(shown("#obeya-rooms"), "none");
  assert.equal(shown("body > .foot"), "none");
  assert.notEqual(shown("#obeya-box"), "none");
});
