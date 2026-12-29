// The tour: it opens once on a first sign-in and marks that it did, walks
// every part of the page, shows menus through the parts' quiet show hooks
// and the account menu itself, closes what it opened, and never writes
// the address. The page is the oracle's jsdom (u8-page.mjs).
import test from "node:test";
import assert from "node:assert/strict";
import { openPage, part, windowOr } from "./u8-page.mjs";

async function mounted(toured) {
  const page = await openPage({ "GET /state": { body: { login: "ana", factory: "acme-web" } }, "POST /toured": { body: { toured: true } } }, { toured });
  const account = await part("account");
  const tour = await part("tour");
  account.mountAccount(page.ctx);
  tour.mountTour(page.ctx);
  return { ...page, tour };
}

const next = (p) => p.$("#obeya-tour .obeya-tour-foot .obeya-primary").click();

test("a first sign-in opens the tour after a short wait, once, and marks it", async (t) => {
  if (!windowOr(t)) return;
  const p = await mounted(false);
  const dlg = p.$("#obeya-tour");
  await p.settled(100);
  assert.equal(dlg.open, false, "not before the wait");
  await p.settled(450);
  assert.equal(dlg.open, true, "then it opens");
  assert.equal(p.$("#obeya-tour h2").textContent, "A tour of Obeya");
  assert.equal(dlg.dataset.obeyaStep, "start-1");
  assert.equal(dlg.dataset.obeyaPoints, "none");
  assert.ok(p.asks.some((a) => a.method === "POST" && a.path === "/toured" && a.body === "{}"), "the annex hears it was offered");
  p.byText("#obeya-tour .obeya-tour-foot button", "Not now").click();
  assert.equal(dlg.open, false, "Not now closes it");
  assert.equal(p.route(), "/");
});

test("a person who had the tour does not get it again", async (t) => {
  if (!windowOr(t)) return;
  const p = await mounted(true);
  await p.settled(600);
  assert.equal(p.$("#obeya-tour").open, false);
  assert.ok(!p.asks.some((a) => a.path === "/toured"));
});

test("every part is walked, its menus shown through the hooks and closed again, the address untouched", async (t) => {
  if (!windowOr(t)) return;
  const p = await mounted(true);
  const shown = [];
  const board = [];
  p.tour.tourShows({
    showMega: (w) => {
      shown.push(w);
      p.$("#obeya-mega").hidden = w === null;
    },
    showBoard: (on) => board.push(on),
  });
  await p.settled();
  p.$("#obeya-user").click();
  p.byText(".obeya-up-item", "Take the tour").click();
  const dlg = p.$("#obeya-tour");
  assert.ok(dlg.open);
  const names = p.$$("#obeya-tour .obeya-tour-parts button").map((b) => b.textContent);
  assert.deepEqual(names, ["Obeya", "Chats", "Your list", "Tasks", "Milestones", "Pinned chats", "Search", "Your account"]);
  const seen = [];
  let menuOnAccount = false;
  for (let i = 0; i < 40 && dlg.open; i++) {
    seen.push(dlg.dataset.obeyaStep + ":" + dlg.dataset.obeyaPoints);
    if (dlg.dataset.obeyaStep === "account-1") menuOnAccount = !p.$("#obeya-user-pop").hidden;
    assert.equal(p.route(), "/", "no step writes the address");
    next(p);
  }
  assert.deepEqual(seen, [
    "start-1:none", "chats-1:yes", "chats-2:yes", "chats-3:yes", "side-1:yes", "side-2:yes", "tasks-1:yes",
    "milestones-1:yes", "milestones-2:no", "milestones-3:no", "milestones-4:no", "milestones-5:no", "pins-1:yes",
    "search-1:yes", "account-1:yes",
  ]);
  assert.ok(menuOnAccount, "the account step opens the account menu");
  assert.equal(dlg.open, false, "Done ends it");
  assert.deepEqual(shown, ["tasks", "milestones", null, "pins", null], "each menu shown, then closed");
  assert.deepEqual(board, [true, false], "the board shown for its steps, then closed");
  assert.ok(p.$("#obeya-user-pop").hidden, "the account menu it opened is closed");
  assert.equal(p.route(), "/");
});

test("a part is one press away, Back steps back, and the card's way out and Escape end it", async (t) => {
  if (!windowOr(t)) return;
  const p = await mounted(true);
  await p.settled();
  const dlg = p.$("#obeya-tour");
  p.tour.startTour(null);
  p.byText("#obeya-tour .obeya-tour-parts button", "Milestones").click();
  assert.equal(dlg.dataset.obeyaStep, "milestones-1");
  assert.equal(p.byText("#obeya-tour .obeya-tour-parts button", "Milestones").getAttribute("aria-current"), "step");
  p.byText("#obeya-tour .obeya-tour-foot .obeya-btn", "Back").click();
  assert.equal(dlg.dataset.obeyaStep, "tasks-1");
  const x = p.$("#obeya-tour .obeya-tour-card > button.obeya-tour-x");
  assert.ok(x && x.getAttribute("aria-label") === "Leave the tour" && x.type === "button");
  x.click();
  assert.equal(dlg.open, false);
  p.tour.startTour(null);
  assert.equal(dlg.dataset.obeyaStep, "start-1", "it starts again from the start");
  dlg.dispatchEvent(new p.w.Event("cancel", { cancelable: true }));
  assert.equal(dlg.open, false, "Escape leaves it");
  assert.equal(p.route(), "/");
});

test("the tour mark is read from the page store: unknown offers nothing", async (t) => {
  if (!windowOr(t)) return;
  const p = await mounted(null);
  await p.settled(600);
  assert.equal(p.$("#obeya-tour").open, false);
  assert.ok(!p.asks.some((a) => a.path === "/toured"));
});

test("a part whose menu is hidden is said not to be there", async (t) => {
  if (!windowOr(t)) return;
  const p = await mounted(true);
  await p.settled();
  p.tour.startTour(null);
  p.byText("#obeya-tour .obeya-tour-parts button", "Tasks").click();
  const dlg = p.$("#obeya-tour");
  assert.equal(dlg.dataset.obeyaStep, "tasks-1");
  assert.equal(dlg.dataset.obeyaPoints, "no", "the menu is in the page but hidden");
  p.$("#obeya-tour .obeya-tour-x").click();
});

test("a Milestones view the person had open stays open when the tour ends", async (t) => {
  if (!windowOr(t)) return;
  const p = await mounted(true);
  const board = [];
  p.tour.tourShows({ showBoard: (on) => board.push(on) });
  await p.settled();
  const sheet = p.$("#obeya-sheet");
  sheet.innerHTML = '<div class="obeya-board-cols"></div>';
  sheet.showModal();
  p.tour.startTour(null);
  p.byText("#obeya-tour .obeya-tour-parts button", "Milestones").click();
  next(p);
  assert.equal(p.$("#obeya-tour").dataset.obeyaStep, "milestones-2");
  p.$("#obeya-tour .obeya-tour-x").click();
  assert.deepEqual(board, [], "the tour opened no board and closes none");
  assert.equal(sheet.open, true, "the person's view is as it was");
});

test("the tour's stylesheet parses whole, its dialog rule kept", async (t) => {
  if (!windowOr(t)) return;
  const { readFileSync } = await import("node:fs");
  const css = readFileSync(new URL("../src/view/debug.css", import.meta.url), "utf8");
  let depth = 0;
  for (const ch of css.replace(/\/\*[\s\S]*?\*\//g, "")) {
    if (ch === "{") depth++;
    if (ch === "}") depth--;
    assert.ok(depth >= 0, "no brace closes what is not open");
  }
  assert.equal(depth, 0, "every brace closed");
  const p = await openPage({});
  const style = p.d.createElement("style");
  style.textContent = css;
  p.d.head.append(style);
  const rules = [...style.sheet.cssRules].map((r) => r.selectorText).filter(Boolean);
  assert.ok(rules.includes("dialog.obeya-tour"), "the tour dialog's own rule is there");
});

test("the tour promises nothing that the room leaves out", async () => {
  const { TOUR } = await part("tour");
  const said = TOUR.flatMap((p) => p.steps.map((s) => s.text));
  assert.ok(said.length > 10, "the steps are read");
  assert.deepEqual(said.filter((text) => /sign(ing)? out|images|files|\brooms\b/i.test(text)), []);
});
