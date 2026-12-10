// The board (U1) under a browser's own window, as the fixture serves the
// page: under its base, the sheet the board draws in, and a fake source
// that answers the releases, the tickets, a move, a plan and its apply as
// the annex does (crates/obeya/src/web/api.rs). The address must always
// name the view on screen: open pushes view=milestones, a proposal and its
// end replace it with and without plan=auto, Done and the close take the
// view out with a replace, and a card's title leaves the board in history
// and pushes the ticket's chat. The release rules are industry's: an epic
// never goes into current (D8), and the plan comes from POST
// /releases/plan. The window is the oracle's jsdom; where the oracle has
// not been installed these tests say so and stay aside.
import { createRequire } from "node:module";
import test from "node:test";
import assert from "node:assert/strict";

const requireFromOracle = createRequire(new URL("../prototype/oracle/package.json", import.meta.url));
let JSDOM = null;
try {
  JSDOM = requireFromOracle("jsdom").JSDOM;
} catch {
  // The pages step installs the oracle; a room run on a bare checkout has no window to borrow.
}

const PAGE = `<!doctype html><html><head><base href="/app/"></head><body>
<div class="obeya-toast" id="obeya-toast" hidden></div>
<dialog class="obeya-sheet" id="obeya-sheet" aria-labelledby="obeya-sheet-title"></dialog></body></html>`;

const unit = (pin, title, tickets, more = {}) => ({ pin, title, fixed: true, frozen: false, urgent: false, pinned: false, tickets, ...more });
const tk = (issue, title, stage = "open") => ({ issue, title, stage, urgent: false, chosen: false });

/** A small world of releases: an epic in next, an epic and three tickets in the backlog. */
function world() {
  return {
    slots: [
      { slot: "current", title: "0.8 Hiljainen Hirvi", version: "0.8", units: [unit({ issue: 406 }, "Copy keeps the line breaks", [tk(406, "Copy keeps the line breaks", "finished")]), unit({ issue: 440 }, "Footer overlaps", [tk(440, "Footer overlaps", "underway")])] },
      { slot: "next", title: "0.9 Ripeä Ilves", version: "0.9", units: [unit({ epic: 421 }, "Dark mode", [tk(422, "Tokens", "finished"), tk(424, "Charts read in dark", "review")])] },
      {
        slot: "backlog",
        title: "0.10 Kirkas Kettu",
        version: "0.10",
        units: [
          unit({ epic: 436 }, "Weekly report by email", [tk(437, "Collect the week"), tk(451, "Weekly summary")]),
          unit({ issue: 455 }, "Undo", [tk(455, "Undo")]),
          unit({ issue: 456 }, "Who else", [tk(456, "Who else")]),
          unit({ issue: 457 }, "Faster", [tk(457, "Faster")]),
        ],
      },
    ],
    basis: "b1",
  };
}

const TICKETS = {
  tickets: [
    { n: 406, title: "Copy keeps the line breaks", stage: "ship" },
    { n: 440, title: "Footer overlaps", stage: "build", frozen: true },
    { n: 422, title: "Tokens", stage: "ship" },
    { n: 424, title: "Charts read in dark", stage: "review" },
    { n: 437, title: "Collect the week", stage: "queue" },
    { n: 451, title: "Weekly summary", stage: "queue" },
    { n: 455, title: "Undo", stage: "queue", urgent: true },
    { n: 456, title: "Who else", stage: "queue" },
    { n: 457, title: "Faster", stage: "queue" },
  ],
  left_out: [],
};

/**
 * A source that answers as the annex does, and keeps what it was asked. A
 * move made on a board that is not the annex's now is refused, as
 * world.rs refuses it. `answer` may answer a path in its own way first.
 */
function fakeSource(answer = {}) {
  const asked = [];
  let rel = world();
  const source = {
    asked,
    /** The annex's board changes under the page (the factory moved on). */
    moveOn(basis) {
      rel = { ...rel, basis };
    },
    async request(method, path, body) {
      asked.push({ method, path, body: body === undefined ? undefined : JSON.parse(body) });
      const own = answer[method + " " + path];
      if (own) {
        const a = await own(structuredClone(rel), body === undefined ? undefined : JSON.parse(body));
        if (a) return a;
      }
      if (method === "GET" && path === "/releases") return { ok: true, status: 200, body: structuredClone(rel) };
      if (method === "GET" && path === "/tickets") return { ok: true, status: 200, body: structuredClone(TICKETS) };
      if (method === "POST" && path === "/releases/plan") {
        const b = world();
        const moved = b.slots[2].units.splice(1, 1);
        b.slots[1].units.push(...moved);
        const board = Object.fromEntries(b.slots.map((s) => [s.slot, s.units.map((u) => ({ pin: u.pin, tickets: u.tickets.map((t) => ({ issue: t.issue, stage: t.stage, urgent: false })) }))]));
        return { ok: true, status: 200, body: { plan: { board, moves: [], basis: rel.basis }, moved: 1, urgent: 1 } };
      }
      if (method === "POST" && path === "/releases/apply") {
        rel = world();
        rel.slots[1].units.push(...rel.slots[2].units.splice(1, 1));
        rel.basis = "b2";
        return { ok: true, status: 200, body: { ok: true, said: "The plan is applied: 1 tickets moved. The factory takes them in this order.", moved: 1 } };
      }
      if (method === "POST" && path === "/releases/move") {
        const m = JSON.parse(body);
        if (m.pin.epic && m.to === "current") return { ok: false, status: 409, body: { error: "Epic refused.", stale: true } };
        if (m.basis !== undefined && m.basis !== rel.basis) return { ok: false, status: 409, body: { error: "The releases changed since you last looked. Look at them again, and move it once more.", stale: true } };
        const slots = rel.slots;
        let u = null;
        for (const s of slots) {
          const i = s.units.findIndex((x) => JSON.stringify(x.pin) === JSON.stringify(m.pin));
          if (i >= 0) u = s.units.splice(i, 1)[0];
        }
        const to = slots.find((s) => s.slot === m.to).units;
        to.splice(m.at === undefined ? to.length : m.at, 0, u);
        rel = { ...rel, basis: rel.basis + "+" };
        return { ok: true, status: 200, body: { ok: true, said: "moved" } };
      }
      return { ok: false, status: 404, body: null };
    },
    get(path) {
      return source.request("GET", path);
    },
  };
  return source;
}

/** Opens the page the way the fixture serves it, under its base, and mounts the board on it. */
async function openRoom(at = "/app/", answer = {}) {
  const dom = new JSDOM(PAGE, { url: "http://127.0.0.1:9" + at, pretendToBeVisual: true });
  const w = dom.window;
  w.HTMLDialogElement.prototype.showModal = function () { this.open = true; };
  w.HTMLDialogElement.prototype.close = function () { this.open = false; this.dispatchEvent(new w.Event("close")); };
  w.matchMedia = () => ({ matches: false, addEventListener() {} });
  w.Element.prototype.scrollIntoView = function () {};
  w.Element.prototype.animate = function () { return { cancel() {} }; };
  for (const k of ["window", "document", "Node", "Element", "HTMLElement", "DocumentFragment", "Text", "Comment", "SVGElement", "MutationObserver", "Event", "MouseEvent"]) {
    globalThis[k] = w[k] ?? w;
  }
  const board = await import(new URL("../dist/view/board.js", import.meta.url).href);
  const source = fakeSource(answer);
  const toasts = [];
  const ctx = { document: w.document, store: { state: { phase: "ready" } }, source, toast: (t) => toasts.push(t), confirm: async () => true };
  board.mountBoard(ctx);
  const route = () => {
    const l = w.location;
    const p = l.pathname.startsWith("/app") ? l.pathname.slice(4) : l.pathname;
    return (p || "/") + l.search + l.hash;
  };
  const sheet = w.document.getElementById("obeya-sheet");
  const until = async (cond, ms = 3000) => {
    const end = Date.now() + ms;
    for (;;) {
      const v = cond();
      if (v || Date.now() > end) return v;
      await new Promise((r) => setTimeout(r, 10));
    }
  };
  const cols = () => [...sheet.querySelectorAll(".obeya-board-col")];
  // Drawn once the releases are read: the placeholders are columns too.
  const drawn = () => until(() => cols().length === 3 && !!sheet.querySelector(".obeya-board-card"));
  const inCol = (slot, n) => !!cols().find((c) => c.querySelector(".obeya-ms-when")?.textContent === slot)?.querySelector('.obeya-board-card[data-obeya-n="' + n + '"]');
  return { w, ctx, board, source, toasts, route, sheet, until, cols, inCol, drawn };
}

const skip = (t) => {
  if (JSDOM) return false;
  t.skip("the oracle's jsdom is not installed here (npm ci in the oracle folder)");
  return true;
};

test("opening the board pushes view=milestones and draws current, next and the backlog", async (t) => {
  if (skip(t)) return;
  const { w, ctx, board, route, sheet, until, cols, drawn } = await openRoom();
  const steps = w.history.length;
  board.openBoard(ctx);
  assert.equal(route(), "/?view=milestones", "the address names the board");
  assert.equal(w.history.length, steps + 1, "opening is a step of its own");
  assert.ok(await drawn(), "three columns");
  assert.equal(cols().map((c) => c.querySelector(".obeya-ms-when").textContent).join(), "current,next,backlog");
  assert.match(cols()[0].querySelector("h3").textContent, /^0\.8 /);
  assert.match(sheet.textContent, /which takes patches/);
  assert.ok(sheet.open && sheet.classList.contains("obeya-wide"), "the sheet is open and wide");
  assert.ok(sheet.querySelector('details.obeya-bg[data-obeya-epic="436"] > summary.obeya-bg-head'), "an epic folds by a native details");
  assert.ok(sheet.querySelector(".obeya-board-card.obeya-almost"), "ready to merge is almost done");
  assert.equal(board.columnHead(cols()[1]).className, "obeya-ms-top", "a column's head is its first child");
});

test("the board answers a route it follows: back closes it, forward opens it", async (t) => {
  if (skip(t)) return;
  const { w, ctx, board, route, sheet, until, cols, drawn } = await openRoom();
  board.openBoard(ctx);
  await drawn();
  w.history.back();
  assert.ok(await until(() => !sheet.open), "back closes the board");
  assert.equal(route(), "/");
  assert.ok(!sheet.classList.contains("obeya-wide"), "and takes its width away");
  w.history.forward();
  assert.ok(await until(() => sheet.open) && (await drawn()), "forward opens it again");
});

test("a page opened at view=milestones opens the board", async (t) => {
  if (skip(t)) return;
  const { sheet, until, cols, drawn } = await openRoom("/app/t/455?view=milestones");
  assert.ok(await until(() => sheet.open) && (await drawn()), "the board is drawn from the address");
});

test("Auto release proposes through the annex, and Apply saves it", async (t) => {
  if (skip(t)) return;
  const { ctx, board, source, toasts, route, sheet, until, cols, inCol, drawn } = await openRoom();
  board.openBoard(ctx);
  await drawn();
  sheet.querySelector(".obeya-btn.obeya-auto").click();
  const banner = await until(() => sheet.querySelector(".obeya-plan-banner"));
  assert.ok(banner, "a plan is proposed");
  assert.ok(source.asked.some((a) => a.method === "POST" && a.path === "/releases/plan"), "the plan is the annex's");
  assert.match(banner.textContent, /Nothing is saved until you apply/);
  assert.match(banner.textContent, /into the next release/);
  assert.equal(route(), "/?view=milestones&plan=auto", "a proposal is in the address");
  assert.ok(inCol("next", 455) && sheet.querySelector('.obeya-board-card[data-obeya-n="455"] .obeya-bc-from'), "the moved card says where from");
  assert.ok(!cols()[0].querySelector(".obeya-bc-from"), "current stays as it is");
  [...sheet.querySelectorAll(".obeya-plan-banner .obeya-btn")].find((b) => b.textContent === "Apply plan").click();
  assert.ok(await until(() => !sheet.querySelector(".obeya-plan-banner") && inCol("next", 455)), "applied, the board is read again");
  const apply = source.asked.find((a) => a.path === "/releases/apply");
  assert.deepEqual(apply.body, { basis: "b1" }, "the plan is applied on the board it was made on");
  assert.equal(route(), "/?view=milestones", "the proposal leaves the address");
  assert.match(sheet.querySelector("#obeya-board-save").textContent, /saved/);
  assert.ok(toasts.some((x) => /The plan is applied/.test(x)));
});

test("Done takes the board out of the address without a step, a card's title leaves it in history", async (t) => {
  if (skip(t)) return;
  const { w, ctx, board, route, sheet, until, cols, drawn } = await openRoom();
  board.openBoard(ctx);
  await drawn();
  const steps = w.history.length;
  [...sheet.querySelectorAll(".obeya-sheet-foot .obeya-btn")].find((b) => b.textContent === "Done").click();
  assert.ok(!sheet.open, "Done closes the sheet");
  assert.equal(route(), "/");
  assert.equal(w.history.length, steps, "with a replace, so back does not open it again");
  board.openBoard(ctx);
  await drawn();
  sheet.querySelector('.obeya-board-card[data-obeya-n="456"] .obeya-bc-title').click();
  assert.equal(route(), "/t/456", "a card's title opens its ticket's chat");
  assert.ok(!sheet.open, "and the board closes");
  w.history.back();
  assert.ok(await until(() => sheet.open && route() === "/?view=milestones"), "back comes to the board again");
});

test("an epic never goes into current: its release offers none, and a move there is refused here", async (t) => {
  if (skip(t)) return;
  const { ctx, board, source, toasts, sheet, until, cols, drawn } = await openRoom();
  board.openBoard(ctx);
  await drawn();
  const offers = (sel) => [...sel.options].map((o) => o.textContent).join(" ");
  assert.equal(offers(sheet.querySelector('summary select[aria-label="Release of epic #436"]')), "0.9 0.10");
  assert.equal(offers(sheet.querySelector('select[aria-label="Release of #455"]')), "0.8 0.9 0.10");
  assert.ok(!sheet.querySelector('.obeya-board-card[data-obeya-n="437"] select'), "a card in an epic has no release of its own");
  const moves = () => source.asked.filter((a) => a.path === "/releases/move").length;
  assert.equal(await board.moveTo(ctx, 437, "current"), false, "the epic's ticket stays");
  assert.equal(moves(), 0, "no move is asked of the annex");
  assert.ok(toasts.includes("Epic #436 goes to the next release or later: the current release takes bugs and chores only."));
  assert.equal(await board.moveTo(ctx, 455, "current"), true, "a ticket on its own goes in, as a patch");
  const move = source.asked.find((a) => a.path === "/releases/move");
  assert.deepEqual(move.body, { pin: { issue: 455 }, to: "current", basis: "b1" });
});

test("an arrow moves a unit one place past its neighbour, by its place in the release", async (t) => {
  if (skip(t)) return;
  const { ctx, board, source, sheet, until, cols, drawn } = await openRoom();
  board.openBoard(ctx);
  await drawn();
  sheet.querySelector('[aria-label="Move #456 up"]').click();
  const move = await until(() => source.asked.find((a) => a.path === "/releases/move"));
  assert.deepEqual(move.body, { pin: { issue: 456 }, to: "backlog", at: 1, basis: "b1" }, "before #455, the second unit");
  const order = () => [...cols()[2].querySelectorAll(".obeya-board-card:not(.obeya-done)")].map((c) => c.dataset.obeyaN).join(" ");
  assert.ok(await until(() => order() === "437 451 456 455 457"), "drawn again in the new order: " + order());
  assert.ok(sheet.querySelector('[aria-label="Move epic #436 up"]').disabled, "the first unit has no way up");
});

test("prioritize opens the board at the ticket and finds it", async (t) => {
  if (skip(t)) return;
  const { ctx, board, route, sheet, until, drawn } = await openRoom("/app/t/451");
  board.prioritize(ctx, 451);
  assert.equal(route(), "/t/451?view=milestones");
  const card = await until(() => sheet.querySelector('.obeya-board-card.obeya-found[data-obeya-n="451"]'));
  assert.ok(card, "the card is outlined");
  assert.equal(card.closest("details").open, true, "its epic unfolded");
  assert.equal(sheet.ownerDocument.activeElement, card.querySelector(".obeya-bc-title"), "its title has focus");
});

test("a card the board drew lifts after a held press, and let go over a release it moves there", async (t) => {
  if (skip(t)) return;
  const { w, ctx, board, source, sheet, drawn, inCol, until } = await openRoom();
  board.openBoard(ctx);
  await drawn();
  const card = sheet.querySelector('.obeya-board-card[data-obeya-n="457"]');
  const pointer = (node, type, x = 10, y = 10) => {
    const e = new w.MouseEvent(type, { bubbles: true, cancelable: true, button: 0, buttons: type === "pointerup" ? 0 : 1, clientX: x, clientY: y });
    Object.defineProperty(e, "pointerId", { value: 1 });
    return node.dispatchEvent(e);
  };
  const next = sheet.querySelectorAll(".obeya-board-list")[1];
  w.document.elementFromPoint = () => next;
  pointer(card.querySelector(".obeya-bc-rank"), "pointerdown");
  assert.ok(card.classList.contains("obeya-holding"), "a card made by the template holds on the page");
  await new Promise((r) => setTimeout(r, 1100));
  assert.ok(card.classList.contains("obeya-armed"), "and lifts once the hold is over");
  pointer(card, "pointermove", 200, 400);
  assert.ok(sheet.querySelector('.obeya-ghost[data-obeya-n="457"]') && next.classList.contains("obeya-drop-end"), "carried over next, to its end");
  pointer(card, "pointerup", 200, 400);
  const move = await (async () => { for (let i = 0; i < 100; i++) { const m = source.asked.find((a) => a.path === "/releases/move"); if (m) return m; await new Promise((r) => setTimeout(r, 10)); } return null; })();
  assert.deepEqual(move?.body, { pin: { issue: 457 }, to: "next", basis: "b1" }, "the move is the annex's");
  assert.ok(await until(() => inCol("next", 457)), "and the board is drawn again with it there");
});

test("an epic held over current has no place to land there, and the column says why", async (t) => {
  if (skip(t)) return;
  const { w, ctx, board, source, toasts, sheet, drawn, inCol } = await openRoom();
  board.openBoard(ctx);
  await drawn();
  const why = () => sheet.querySelectorAll(".obeya-board-col")[0].querySelector(".obeya-board-why");
  assert.ok(why() && why().hidden, "current says nothing until then");
  const g = sheet.querySelector('details.obeya-bg[data-obeya-epic="436"]').closest(".obeya-board-group");
  const current = sheet.querySelectorAll(".obeya-board-list")[0];
  w.document.elementFromPoint = () => current;
  const pointer = (node, type, x = 10, y = 10) => {
    const e = new w.MouseEvent(type, { bubbles: true, cancelable: true, button: 0, buttons: type === "pointerup" ? 0 : 1, clientX: x, clientY: y });
    Object.defineProperty(e, "pointerId", { value: 1 });
    return node.dispatchEvent(e);
  };
  pointer(g.querySelector("summary b"), "pointerdown");
  await new Promise((r) => setTimeout(r, 1100));
  assert.ok(g.classList.contains("obeya-armed"), "an epic held by its head lifts");
  pointer(g, "pointermove", 200, 400);
  const copied = sheet.querySelector(".obeya-ghost select");
  assert.equal(copied?.selectedOptions[0]?.textContent, "0.10", "the copy shows the epic's release as chosen");
  assert.ok(!current.classList.contains("obeya-drop-end") && !sheet.querySelector(".obeya-drop-before"), "no drop line over current");
  assert.ok(!why().hidden && why().textContent === "The current release takes bugs and chores only.", "the column says why");
  assert.equal(sheet.querySelectorAll(".obeya-board-why").length, 1, "once");
  pointer(g, "pointerup", 200, 400);
  assert.ok(why().hidden, "let go, the words go");
  await new Promise((r) => setTimeout(r, 50));
  assert.ok(!source.asked.some((a) => a.path === "/releases/move") && !toasts.length && inCol("backlog", 437), "and nothing moves");
});

/** An answer held back until the test lets it go. */
function held() {
  let go;
  const gate = new Promise((r) => (go = r));
  return { gate, go: () => go() };
}

/** Collects what the board throws away unhandled while `fn` runs. */
async function noThrows(fn) {
  const thrown = [];
  const keep = (e) => thrown.push(e);
  process.on("unhandledRejection", keep);
  try {
    await fn();
    await new Promise((r) => setTimeout(r, 50));
  } finally {
    process.off("unhandledRejection", keep);
  }
  return thrown;
}

const pointerOn = (w) => (node, type, x = 10, y = 10) => {
  const e = new w.MouseEvent(type, { bubbles: true, cancelable: true, button: 0, buttons: type === "pointerup" ? 0 : 1, clientX: x, clientY: y });
  Object.defineProperty(e, "pointerId", { value: 1 });
  return node.dispatchEvent(e);
};

test("two quick presses on an arrow both land, the second on the board the first left", async (t) => {
  if (skip(t)) return;
  const { ctx, board, source, toasts, sheet, until, cols, drawn } = await openRoom();
  board.openBoard(ctx);
  await drawn();
  const first = sheet.querySelector('[aria-label="Move #455 down"]');
  first.click();
  first.click();
  const moves = () => source.asked.filter((a) => a.path === "/releases/move");
  assert.equal(moves().length, 1, "the second press waits for the first");
  assert.ok(await until(() => toasts.length > 1), "and then lands: " + toasts.join(" | "));
  assert.equal(moves().length, 2);
  assert.equal(moves()[1].body.basis, "b1+", "made on the board the first one left");
  assert.ok(!toasts.some((x) => /changed since/.test(x)), "nothing is refused: " + toasts.join(" | "));
  const order = [...cols()[2].querySelectorAll(".obeya-board-card:not(.obeya-done)")].map((c) => c.dataset.obeyaN).join(" ");
  assert.equal(order, "437 451 456 457 455", "it moved two places");
});

test("a second quick press still lands when the board is closed while the first one's board is read", async (t) => {
  if (skip(t)) return;
  const late = held();
  let moved = false;
  let reading = false;
  const { ctx, board, source, toasts, sheet, until, drawn } = await openRoom("/app/", {
    "POST /releases/move": () => {
      moved = true;
      return null;
    },
    "GET /releases": () => {
      if (!moved || reading) return null;
      reading = true;
      return late.gate.then(() => null);
    },
  });
  board.openBoard(ctx);
  await drawn();
  const first = sheet.querySelector('[aria-label="Move #455 down"]');
  first.click();
  first.click();
  await until(() => reading);
  [...sheet.querySelectorAll(".obeya-sheet-foot .obeya-btn")].find((b) => b.textContent === "Done").click();
  late.go();
  const moves = () => source.asked.filter((a) => a.path === "/releases/move");
  assert.ok(await until(() => moves().length === 2), "the second press goes out");
  assert.ok(await until(() => toasts.length > 1), toasts.join(" | "));
  assert.equal(moves()[1].body.basis, "b1+", "made on the board the first one left, though the board was closed meanwhile");
  assert.ok(!toasts.some((x) => /changed since/.test(x)), "nothing is refused: " + toasts.join(" | "));
});

test("a move from the ticket's picker asked while another is out waits its turn and lands", async (t) => {
  if (skip(t)) return;
  const late = held();
  let first = true;
  const { ctx, board, source, toasts, sheet, until, inCol, drawn } = await openRoom("/app/", {
    "POST /releases/move": () => (first ? ((first = false), late.gate.then(() => null)) : null),
  });
  board.openBoard(ctx);
  await drawn();
  sheet.querySelector('[aria-label="Move #456 up"]').click();
  const asked = board.moveTo(ctx, 457, "next");
  late.go();
  assert.equal(await asked, true, toasts.join(" | "));
  const moves = source.asked.filter((a) => a.path === "/releases/move");
  assert.equal(moves.length, 2);
  assert.equal(moves[1].body.basis, "b1+", "on the board the first move left");
  assert.ok(await until(() => inCol("next", 457)));
  assert.ok(!toasts.some((x) => /changed since/.test(x)), toasts.join(" | "));
});

test("two moves from the ticket's picker at once are each made on their own read", async (t) => {
  if (skip(t)) return;
  let reads = 0;
  const { ctx, board, source, toasts, sheet, drawn } = await openRoom("/app/", {
    "GET /releases": async () => {
      reads++;
      if (reads === 3) await new Promise((r) => setTimeout(r, 30));
      return null;
    },
  });
  board.openBoard(ctx);
  await drawn();
  [...sheet.querySelectorAll(".obeya-sheet-foot .obeya-btn")].find((b) => b.textContent === "Done").click();
  source.moveOn("b9");
  const both = await Promise.all([board.moveTo(ctx, 455, "next"), board.moveTo(ctx, 455, "current")]);
  assert.deepEqual(both, [true, true], toasts.join(" | "));
  const moves = source.asked.filter((a) => a.path === "/releases/move").map((a) => a.body);
  assert.deepEqual(moves, [
    { pin: { issue: 455 }, to: "next", basis: "b9" },
    { pin: { issue: 455 }, to: "current", basis: "b9+" },
  ]);
  assert.ok(!toasts.some((x) => /changed since/.test(x)), toasts.join(" | "));
});

test("a move from the ticket's picker whose read an opening of the board overtakes moves on the newer read", async (t) => {
  if (skip(t)) return;
  let reads = 0;
  const { ctx, board, source, toasts, sheet, drawn } = await openRoom("/app/", {
    "GET /releases": async () => {
      reads++;
      if (reads === 3) await new Promise((r) => setTimeout(r, 60));
      return null;
    },
  });
  board.openBoard(ctx);
  await drawn();
  [...sheet.querySelectorAll(".obeya-sheet-foot .obeya-btn")].find((b) => b.textContent === "Done").click();
  source.moveOn("b9");
  const asked = board.moveTo(ctx, 455, "next");
  board.openBoard(ctx);
  assert.equal(await asked, true, toasts.join(" | "));
  assert.equal(source.asked.filter((a) => a.path === "/releases/move").at(-1).body.basis, "b9");
});

test("a card dropped while a move is out waits its turn and lands", async (t) => {
  if (skip(t)) return;
  const late = held();
  let first = true;
  const { w, ctx, board, source, toasts, sheet, until, inCol, drawn } = await openRoom("/app/", {
    "POST /releases/move": () => (first ? ((first = false), late.gate.then(() => null)) : null),
  });
  board.openBoard(ctx);
  await drawn();
  sheet.querySelector('[aria-label="Move #456 up"]').click();
  const pointer = pointerOn(w);
  const next = sheet.querySelectorAll(".obeya-board-list")[1];
  w.document.elementFromPoint = () => next;
  const card = sheet.querySelector('.obeya-board-card[data-obeya-n="457"]');
  pointer(card.querySelector(".obeya-bc-rank"), "pointerdown");
  await new Promise((r) => setTimeout(r, 1100));
  pointer(card, "pointermove", 200, 400);
  assert.ok(next.classList.contains("obeya-drop-end"), "it shows where it would land");
  pointer(card, "pointerup", 200, 400);
  late.go();
  assert.ok(await until(() => source.asked.filter((a) => a.path === "/releases/move").length === 2), "the drop goes out once the first is made");
  const moves = source.asked.filter((a) => a.path === "/releases/move").map((a) => a.body);
  assert.deepEqual(moves[1], { pin: { issue: 457 }, to: "next", basis: "b1+" });
  assert.ok(await until(() => inCol("next", 457)), toasts.join(" | "));
});

test("a move nobody answered reads the board again, since the factory may have made it", async (t) => {
  if (skip(t)) return;
  const { ctx, board, source, toasts, drawn } = await openRoom("/app/", { "POST /releases/move": () => ({ ok: false, status: 0, body: null }) });
  board.openBoard(ctx);
  await drawn();
  const reads = () => source.asked.filter((a) => a.path === "/releases").length;
  const before = reads();
  assert.equal(await board.moveTo(ctx, 455, "next"), false);
  assert.equal(toasts.at(-1), "Cannot read the factory now.");
  assert.equal(reads(), before + 2, "the read of the move, and the read after it");
});

test("Apply stays busy until the board it left is read", async (t) => {
  if (skip(t)) return;
  const late = held();
  let applied = false;
  const { ctx, board, sheet, until, drawn } = await openRoom("/app/", {
    "POST /releases/apply": () => {
      applied = true;
      return null;
    },
    "GET /releases": () => (applied ? late.gate.then(() => null) : null),
  });
  board.openBoard(ctx);
  await drawn();
  sheet.querySelector(".obeya-btn.obeya-auto").click();
  await until(() => sheet.querySelector(".obeya-plan-banner"));
  const apply = [...sheet.querySelectorAll(".obeya-plan-banner .obeya-btn")].find((b) => b.textContent === "Apply plan");
  apply.click();
  await until(() => applied);
  await new Promise((r) => setTimeout(r, 30));
  assert.ok(apply.disabled && apply.getAttribute("aria-busy") === "true", "still busy while the board is read again");
  late.go();
  assert.ok(await until(() => !sheet.querySelector(".obeya-plan-banner")));
});

test("a move the annex refuses draws the board again, so the picker shows where the ticket is", async (t) => {
  if (skip(t)) return;
  const { ctx, board, toasts, sheet, until, inCol, drawn } = await openRoom("/app/", { "POST /releases/move": () => ({ ok: false, status: 500, body: null }) });
  board.openBoard(ctx);
  await drawn();
  const sel = sheet.querySelector('select[aria-label="Release of #455"]');
  sel.value = "1";
  sel.dispatchEvent(new globalThis.Event("change"));
  assert.ok(await until(() => toasts.length > 0));
  const now = sheet.querySelector('select[aria-label="Release of #455"]');
  assert.equal(now.value, "2", "the picker says the backlog again");
  assert.ok(inCol("backlog", 455) && !now.disabled, "where the ticket is, and it may be chosen again");
});

test("a write refused without industry's words does not say the factory cannot be read", async (t) => {
  if (skip(t)) return;
  const { ctx, board, toasts, drawn } = await openRoom("/app/", { "POST /releases/move": () => ({ ok: false, status: 500, body: null }) });
  board.openBoard(ctx);
  await drawn();
  assert.equal(await board.moveTo(ctx, 455, "next"), false);
  assert.equal(toasts.length, 1);
  assert.notEqual(toasts[0], "Cannot read the factory now.", "a refused write is not a failed read");
});

test("releases with a ticket that is not one are unreadable, not a board left reading", async (t) => {
  if (skip(t)) return;
  let room;
  const thrown = await noThrows(async () => {
    room = await openRoom("/app/", {
      "GET /releases": (rel) => {
        rel.slots[2].units[1].tickets.push(null);
        return { ok: true, status: 200, body: rel };
      },
    });
    room.board.openBoard(room.ctx);
    await room.until(() => room.board.boardRead().kind !== "loading" && room.board.boardRead().kind !== "idle");
  });
  assert.deepEqual(thrown.map(String), [], "nothing thrown");
  assert.equal(room.board.boardRead().kind, "unread", "U2 is told the releases cannot be read");
  assert.ok(!/Reading the releases/.test(room.sheet.textContent), "and the sheet does not stay reading");
});

test("a plan whose board is not one is said to be unreadable, and the board stays live", async (t) => {
  if (skip(t)) return;
  let room;
  const thrown = await noThrows(async () => {
    room = await openRoom("/app/", { "POST /releases/plan": () => ({ ok: true, status: 200, body: { plan: { board: { next: [{ pin: { issue: 455 } }] }, basis: "b1" }, moved: 1, urgent: 0 } }) });
    room.board.openBoard(room.ctx);
    await room.drawn();
    room.sheet.querySelector(".obeya-btn.obeya-auto").click();
    await room.until(() => room.toasts.length > 0);
  });
  const { sheet, route, toasts, source, until } = room;
  assert.deepEqual(thrown.map(String), [], "nothing thrown");
  assert.equal(toasts[0], "The releases cannot be read now.");
  assert.ok(!sheet.querySelector(".obeya-plan-banner") && route() === "/?view=milestones", "no proposal, in the sheet or the address");
  sheet.querySelector('[aria-label="Move #456 up"]').click();
  assert.ok(await until(() => source.asked.some((a) => a.path === "/releases/move")), "a move still goes out");
});

test("a move from the ticket's picker is made on the releases as they are now", async (t) => {
  if (skip(t)) return;
  const { ctx, board, source, toasts, sheet, until, drawn } = await openRoom();
  board.openBoard(ctx);
  await drawn();
  [...sheet.querySelectorAll(".obeya-sheet-foot .obeya-btn")].find((b) => b.textContent === "Done").click();
  source.moveOn("b9");
  assert.equal(await board.moveTo(ctx, 455, "next"), true, toasts.join(" | "));
  assert.equal(source.asked.filter((a) => a.path === "/releases/move").at(-1).body.basis, "b9");
});

test("a plan asked in one opening does not show in the next", async (t) => {
  if (skip(t)) return;
  const late = held();
  const { ctx, board, route, sheet, until, drawn } = await openRoom("/app/", { "POST /releases/plan": () => late.gate.then(() => null) });
  board.openBoard(ctx);
  await drawn();
  sheet.querySelector(".obeya-btn.obeya-auto").click();
  [...sheet.querySelectorAll(".obeya-sheet-foot .obeya-btn")].find((b) => b.textContent === "Done").click();
  board.openBoard(ctx);
  await drawn();
  late.go();
  await new Promise((r) => setTimeout(r, 50));
  assert.ok(!sheet.querySelector(".obeya-plan-banner"), "no proposal nobody asked for here");
  assert.equal(route(), "/?view=milestones");
});

test("while a plan is applied no other move goes out; one asked meanwhile is made after it", async (t) => {
  if (skip(t)) return;
  const late = held();
  const { ctx, board, source, sheet, until, drawn } = await openRoom("/app/", { "POST /releases/apply": () => late.gate.then(() => null) });
  board.openBoard(ctx);
  await drawn();
  sheet.querySelector(".obeya-btn.obeya-auto").click();
  await until(() => sheet.querySelector(".obeya-plan-banner"));
  [...sheet.querySelectorAll(".obeya-plan-banner .obeya-btn")].find((b) => b.textContent === "Apply plan").click();
  const asked = board.moveTo(ctx, 457, "next");
  await new Promise((r) => setTimeout(r, 30));
  assert.equal(source.asked.filter((a) => a.path === "/releases/apply" || a.path === "/releases/move").length, 1, "nothing else while it is out");
  late.go();
  assert.equal(await asked, true, "the move waits, then lands");
  assert.ok(await until(() => !sheet.querySelector(".obeya-plan-banner")));
  const writes = source.asked.filter((a) => a.path === "/releases/apply" || a.path === "/releases/move");
  assert.deepEqual(writes.map((a) => a.path), ["/releases/apply", "/releases/move"]);
  assert.equal(writes[1].body.basis, "b2", "on the board the apply left");
});

test("a card let go over a column with no release moves nothing", async (t) => {
  if (skip(t)) return;
  const { w, ctx, board, source, toasts, sheet, drawn } = await openRoom("/app/", {
    "GET /releases": (rel) => {
      rel.slots.shift();
      return { ok: true, status: 200, body: rel };
    },
  });
  board.openBoard(ctx);
  await drawn();
  const pointer = pointerOn(w);
  const current = sheet.querySelectorAll(".obeya-board-list")[0];
  w.document.elementFromPoint = () => current;
  const card = sheet.querySelector('.obeya-board-card[data-obeya-n="457"]');
  pointer(card.querySelector(".obeya-bc-rank"), "pointerdown");
  await new Promise((r) => setTimeout(r, 1100));
  pointer(card, "pointermove", 200, 400);
  assert.ok(!current.classList.contains("obeya-drop-end") && !sheet.querySelector(".obeya-drop-before"), "no place to land where there is no release");
  pointer(card, "pointerup", 200, 400);
  await new Promise((r) => setTimeout(r, 50));
  assert.ok(!source.asked.some((a) => a.path === "/releases/move") && !toasts.length, "and nothing moves");
});

test("a move from the ticket's picker that cannot be made says why, so the picker need not", async (t) => {
  if (skip(t)) return;
  const { ctx, board, source, toasts, drawn } = await openRoom("/app/", {
    "GET /releases": (rel) => {
      rel.slots.shift();
      return { ok: true, status: 200, body: rel };
    },
  });
  board.openBoard(ctx);
  await drawn();
  const asks = [
    [999, "next", /^#999 /],
    [457, "current", /^#457 .*no current release/],
    [457, "soon", /^#457 .*"soon" is not a release/],
  ];
  for (const [n, to, says] of asks) {
    const before = toasts.length;
    assert.equal(await board.moveTo(ctx, n, to), false, n + " to " + to);
    assert.equal(toasts.length, before + 1, "one note for " + n + " to " + to + ": " + toasts.join(" | "));
    assert.match(toasts.at(-1), says);
  }
  const elsewhere = new JSDOM(PAGE, { url: "http://127.0.0.1:9/app/" }).window.document;
  const said = [];
  assert.equal(await board.moveTo({ ...ctx, document: elsewhere, toast: (x) => said.push(x) }, 457, "next"), false);
  assert.equal(said.length, 1, "a page with no board says so too");
  assert.ok(!source.asked.some((a) => a.path === "/releases/move"), "and nothing is asked of the annex");
});

test("a quick press on an arrow that finds its card at the end of the line says so", async (t) => {
  if (skip(t)) return;
  const { ctx, board, source, toasts, sheet, until, drawn } = await openRoom();
  board.openBoard(ctx);
  await drawn();
  const down = sheet.querySelector('[aria-label="Move #456 down"]');
  down.click();
  down.click();
  assert.ok(await until(() => toasts.length > 1), "two presses, two notes: " + toasts.join(" | "));
  assert.equal(toasts[1], "#456 is last in line already.");
  assert.equal(source.asked.filter((a) => a.path === "/releases/move").length, 1);
});

test("a card dropped before a unit that leaves the column while it waits moves nothing and says so", async (t) => {
  if (skip(t)) return;
  const late = held();
  let first = true;
  const { w, ctx, board, source, toasts, sheet, until, inCol, drawn } = await openRoom("/app/", {
    "POST /releases/move": () => (first ? ((first = false), late.gate.then(() => null)) : null),
  });
  board.openBoard(ctx);
  await drawn();
  const epicAway = board.moveTo(ctx, 436, "next");
  assert.ok(await until(() => source.asked.some((a) => a.path === "/releases/move")), "the epic's move is out");
  const pointer = pointerOn(w);
  const backlog = sheet.querySelectorAll(".obeya-board-list")[2];
  w.document.elementFromPoint = () => backlog;
  const card = sheet.querySelector('.obeya-board-card[data-obeya-n="457"]');
  pointer(card.querySelector(".obeya-bc-rank"), "pointerdown");
  await new Promise((r) => setTimeout(r, 1100));
  pointer(card, "pointermove", 200, -1);
  assert.ok(sheet.querySelector(".obeya-drop-before")?.querySelector('[data-obeya-epic="436"]') || sheet.querySelector('.obeya-drop-before[data-obeya-epic="436"]'), "aimed before the epic");
  pointer(card, "pointerup", 200, -1);
  late.go();
  assert.equal(await epicAway, true);
  assert.ok(await until(() => inCol("next", 437)));
  await until(() => toasts.length > 1, 500);
  assert.equal(source.asked.filter((a) => a.path === "/releases/move").length, 1, "the drop is not made at the end instead: " + toasts.join(" | "));
  assert.equal(toasts.at(-1), "#457 was not moved: the board changed while it waited its turn.");
});

// A page closed while an answer is still out (a frame taken away, the
// oracle's window shut once a scenario is counted) is no place to draw or
// to write an address in: what comes back after it is let go, and nothing
// throws unhandled.
test("a plan answered after the page is gone writes no address and throws nothing", async (t) => {
  if (skip(t)) return;
  const late = held();
  const { w, ctx, board, source, toasts, sheet, until, drawn } = await openRoom("/app/", {
    "POST /releases/plan": () => late.gate.then(() => null),
  });
  board.openBoard(ctx);
  await drawn();
  const thrown = await noThrows(async () => {
    sheet.querySelector(".obeya-btn.obeya-auto").click();
    assert.ok(await until(() => source.asked.some((a) => a.path === "/releases/plan")), "the plan is asked");
    w.close();
    late.go();
    await new Promise((r) => setTimeout(r, 50));
  });
  assert.deepEqual(thrown.map(String), [], "nothing throws once the page is gone");
  assert.deepEqual(toasts, [], "and nothing is said on it");
});

test("a page opened at plan=auto and gone before its read is answered throws nothing", async (t) => {
  if (skip(t)) return;
  const late = held();
  const { w, source } = await openRoom("/app/?view=milestones&plan=auto", {
    "GET /releases": () => late.gate.then(() => null),
  });
  const thrown = await noThrows(async () => {
    w.close();
    late.go();
    await new Promise((r) => setTimeout(r, 50));
  });
  assert.deepEqual(thrown.map(String), [], "nothing throws once the page is gone");
  assert.ok(!source.asked.some((a) => a.path === "/releases/plan"), "and no plan is asked for a page that is gone");
});

test("a move answered after the page is gone asks nothing more and says nothing", async (t) => {
  if (skip(t)) return;
  const late = held();
  const { w, ctx, board, source, toasts, until, drawn } = await openRoom("/app/", {
    "POST /releases/move": () => late.gate.then(() => null),
  });
  board.openBoard(ctx);
  await drawn();
  let moved;
  const thrown = await noThrows(async () => {
    moved = board.moveTo(ctx, 455, "next");
    assert.ok(await until(() => source.asked.some((a) => a.path === "/releases/move")), "the move is out");
    w.close();
    const before = source.asked.length;
    late.go();
    await moved;
    await new Promise((r) => setTimeout(r, 50));
    assert.deepEqual(source.asked.slice(before), [], "nothing more is asked for a page that is gone");
  });
  assert.deepEqual(thrown.map(String), [], "nothing throws");
  assert.deepEqual(toasts, [], "and nothing is said on it");
});

test("a read answered after the page is gone draws nothing and hands no columns over", async (t) => {
  if (skip(t)) return;
  const late = held();
  const { w, ctx, board, sheet } = await openRoom("/app/", {
    "GET /releases": () => late.gate.then(() => null),
  });
  const handed = [];
  const stop = board.onBoardDrawn((cols) => handed.push(cols.length));
  try {
    board.openBoard(ctx);
    const thrown = await noThrows(async () => {
      w.close();
      late.go();
      await new Promise((r) => setTimeout(r, 50));
    });
    assert.deepEqual(thrown.map(String), [], "nothing throws");
    assert.deepEqual(handed, [], "no drawing is handed over for a page that is gone");
    assert.ok(!sheet.querySelector(".obeya-board-card"), "and nothing is drawn");
  } finally {
    stop();
  }
});

test("the seams other parts call on a page that is gone do nothing and throw nothing", async (t) => {
  if (skip(t)) return;
  const { w, ctx, board, source, toasts, drawn } = await openRoom();
  board.openBoard(ctx);
  await drawn();
  w.close();
  const before = source.asked.length;
  const thrown = await noThrows(async () => {
    board.openBoard(ctx);
    board.closeBoard(ctx);
    board.prioritize(ctx, 455);
    assert.equal(await board.moveTo(ctx, 455, "next"), false);
  });
  assert.deepEqual(thrown.map(String), [], "nothing throws");
  assert.deepEqual(source.asked.slice(before), [], "nothing is asked");
  assert.deepEqual(toasts, [], "and nothing is said");
});

test("a queued drop whose board could not be read again says what the read said, as the picker does", async (t) => {
  if (skip(t)) return;
  const late = held();
  let first = true;
  let down = false;
  const { w, ctx, board, source, toasts, sheet, until, drawn } = await openRoom("/app/", {
    "POST /releases/move": () => (first ? ((first = false), late.gate.then(() => { down = true; return { ok: false, status: 0, body: null }; })) : null),
    "GET /releases": () => (down ? { ok: false, status: 0, body: null } : null),
  });
  board.openBoard(ctx);
  await drawn();
  const away = board.moveTo(ctx, 436, "next");
  assert.ok(await until(() => source.asked.some((a) => a.path === "/releases/move")), "the epic's move is out");
  const pointer = pointerOn(w);
  const backlog = sheet.querySelectorAll(".obeya-board-list")[2];
  w.document.elementFromPoint = () => backlog;
  const card = sheet.querySelector('.obeya-board-card[data-obeya-n="457"]');
  pointer(card.querySelector(".obeya-bc-rank"), "pointerdown");
  await new Promise((r) => setTimeout(r, 1100));
  pointer(card, "pointermove", 200, -1);
  pointer(card, "pointerup", 200, -1);
  late.go();
  await away;
  await until(() => toasts.length > 1, 1500);
  await new Promise((r) => setTimeout(r, 100));
  assert.equal(source.asked.filter((a) => a.path === "/releases/move").length, 1, "the drop moves nothing");
  assert.equal(toasts.at(-1), "Cannot read the factory now.", "the drop says the read's own words, as the picker does: " + toasts.join(" | "));
});

test("a word that is not a release is quoted short in its note", async (t) => {
  if (skip(t)) return;
  const { ctx, board, source, toasts, drawn } = await openRoom();
  board.openBoard(ctx);
  await drawn();
  assert.equal(await board.moveTo(ctx, 457, "x".repeat(5000)), false);
  assert.equal(toasts.length, 1);
  assert.ok(toasts[0].length < 120, "the note stays short: " + toasts[0].length);
  assert.match(toasts[0], /^#457 was not moved: "x+…" is not a release\.$/);
  assert.equal(await board.moveTo(ctx, 457, "nope"), false);
  assert.equal(toasts[1], '#457 was not moved: "nope" is not a release.', "a short word is quoted whole");
  assert.equal(source.asked.filter((a) => a.path === "/releases/move").length, 0);
});

test("a word that is not a release on a page that is gone is not said either", async (t) => {
  if (skip(t)) return;
  const { w, ctx, board, source, toasts, drawn } = await openRoom();
  board.openBoard(ctx);
  await drawn();
  w.close();
  const before = source.asked.length;
  assert.equal(await board.moveTo(ctx, 457, "bogus"), false);
  assert.deepEqual(source.asked.slice(before), [], "nothing is asked");
  assert.deepEqual(toasts, [], "and nothing is said: " + toasts.join(" | "));
});

test("a queued drop whose board reads as planning none says what the read said, as the picker does", async (t) => {
  if (skip(t)) return;
  const late = held();
  let first = true;
  let none = false;
  const { w, ctx, board, source, toasts, sheet, until, drawn } = await openRoom("/app/", {
    "POST /releases/move": () => (first ? ((first = false), late.gate.then(() => { none = true; return { ok: false, status: 0, body: null }; })) : null),
    "GET /releases": () => (none ? { ok: false, status: 404, body: { planned: false } } : null),
  });
  board.openBoard(ctx);
  await drawn();
  const away = board.moveTo(ctx, 436, "next");
  assert.ok(await until(() => source.asked.some((a) => a.path === "/releases/move")), "the epic's move is out");
  const pointer = pointerOn(w);
  const backlog = sheet.querySelectorAll(".obeya-board-list")[2];
  w.document.elementFromPoint = () => backlog;
  const card = sheet.querySelector('.obeya-board-card[data-obeya-n="457"]');
  pointer(card.querySelector(".obeya-bc-rank"), "pointerdown");
  await new Promise((r) => setTimeout(r, 1100));
  pointer(card, "pointermove", 200, -1);
  pointer(card, "pointerup", 200, -1);
  late.go();
  await away;
  await until(() => toasts.length > 1, 1500);
  await new Promise((r) => setTimeout(r, 100));
  const read = board.boardRead();
  assert.equal(read.kind, "none");
  assert.equal(source.asked.filter((a) => a.path === "/releases/move").length, 1, "the drop moves nothing");
  assert.equal(toasts.at(-1), read.said, "the drop says the read's own words: " + toasts.join(" | "));
  assert.equal(await board.moveTo(ctx, 457, "next"), false);
  assert.equal(toasts.at(-1), read.said, "and so does the picker");
});

test("a word cut short keeps whole characters and shows no hidden direction marks", async (t) => {
  if (skip(t)) return;
  const { ctx, board, toasts, drawn } = await openRoom();
  board.openBoard(ctx);
  await drawn();
  await board.moveTo(ctx, 457, "x".repeat(23) + "\u{1F600}\u{1F600}");
  assert.equal(toasts[0], '#457 was not moved: "' + "x".repeat(23) + '\u{1F600}…" is not a release.', "the cut keeps the emoji whole");
  assert.ok(!/\\ud83d/i.test(toasts[0]), "no lone surrogate is shown: " + toasts[0]);
  await board.moveTo(ctx, 457, "‮esaeler a ton si");
  assert.ok(!/[‪-‮⁦-⁩‎‏]/.test(toasts[1]), "no direction mark reaches the note: " + JSON.stringify(toasts[1]));
  assert.equal(toasts[1], '#457 was not moved: "esaeler a ton si" is not a release.');
});

test("a move answered while the sheet is off the page leaves the save state as the answer says", async (t) => {
  if (skip(t)) return;
  const late = held();
  const { w, ctx, board, source, toasts, sheet, until, drawn } = await openRoom("/app/", {
    "POST /releases/move": () => late.gate.then(() => null),
  });
  board.openBoard(ctx);
  await drawn();
  const moved = board.moveTo(ctx, 455, "next");
  assert.ok(await until(() => source.asked.some((a) => a.path === "/releases/move")), "the move is out");
  sheet.remove();
  late.go();
  assert.equal(await moved, true, "the factory made the move");
  w.document.body.append(sheet);
  // An epic asked into current is refused after the board is read and drawn again.
  assert.equal(await board.moveTo(ctx, 436, "current"), false);
  assert.equal(toasts.length, 1, "the refusal is said: " + toasts.join(" | "));
  const save = sheet.querySelector("#obeya-board-save");
  assert.ok(save, "the board is drawn again");
  assert.ok(!save.classList.contains("obeya-saving"), "the save state is not left saving: " + save.textContent);
  assert.equal(save.textContent, "✓ All changes saved");
});
