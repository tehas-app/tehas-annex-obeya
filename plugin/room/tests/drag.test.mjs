// The held press of the board (U1): a card lifts only after HOLD, a hand
// that wanders past SLOP before that ends the hold, a card taken away by a
// new drawing ends its hold, a completed hold is not also a click, and a
// drop let go where the unit already is moves nothing. jsdom has no
// pointer events: a press is a mouse event of the pointer's type with a
// pointer id, as the oracle's scenarios send them. The window is the
// oracle's jsdom; where it is not installed these tests stay aside.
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

// The kit's Solid reads the page's document as it loads: a window first.
if (JSDOM) {
  const w = new JSDOM("<!doctype html><body></body>").window;
  for (const k of ["window", "document", "Node", "Element", "HTMLElement", "DocumentFragment", "Text", "Comment", "SVGElement", "MutationObserver"]) globalThis[k] = w[k] ?? w;
}
const drag = JSDOM ? await import(new URL("../dist/view/drag.js", import.meta.url).href) : null;

const skip = (t) => {
  if (JSDOM) return false;
  t.skip("the oracle's jsdom is not installed here (npm ci in the oracle folder)");
  return true;
};

/** A sheet with one list of two cards, each held by `holdToDrag`, and what each mover heard. */
function page() {
  // One hold at a time across the page's windows: a test's hold left
  // going would stand in the next one's way (each test ends it first,
  // before its own clock is mocked).
  const dom = new JSDOM(`<!doctype html><body><dialog id="obeya-sheet" open><section class="obeya-board-col"><ol class="obeya-board-list" data-obeya-ri="2">
<li class="obeya-board-card" data-obeya-n="1"><span class="obeya-bc-rank">1</span><button class="obeya-bc-title" type="button">#1</button><div class="obeya-bc-ctl"><button class="obeya-bc-btn" type="button">↑</button></div></li>
<li class="obeya-board-card" data-obeya-n="2"><span class="obeya-bc-rank">2</span><button class="obeya-bc-title" type="button">#2</button></li>
</ol></section></dialog></body>`, { pretendToBeVisual: true });
  const w = dom.window;
  w.matchMedia = () => ({ matches: false });
  w.Element.prototype.animate = function () { return { cancel() {} }; };
  const d = w.document;
  const heard = [];
  for (const card of d.querySelectorAll(".obeya-board-card")) {
    const n = card.dataset.obeyaN;
    drag.holdToDrag(card, (t) => t.closest(".obeya-board-card") === card, {
      lift: () => heard.push("lift " + n),
      over: () => heard.push("over " + n),
      drop: () => heard.push("drop " + n),
      end: () => heard.push("end " + n),
    });
  }
  const card = (n) => d.querySelector('.obeya-board-card[data-obeya-n="' + n + '"]');
  const pointer = (node, type, x = 10, y = 10, id = 1, o = {}) => {
    const e = new w.MouseEvent(type, { bubbles: true, cancelable: true, button: 0, buttons: o.buttons ?? (type === "pointerup" ? 0 : 1), clientX: x, clientY: y, ctrlKey: !!o.ctrl });
    Object.defineProperty(e, "pointerId", { value: id });
    if (o.kind) Object.defineProperty(e, "pointerType", { value: o.kind });
    return node.dispatchEvent(e);
  };
  return { w, d, heard, card, pointer };
}

test("the hold is the prototype's: a second, ten pixels of slop, an edge of 48", (t) => {
  if (skip(t)) return;
  assert.equal(drag.HOLD, 1000);
  assert.equal(drag.SLOP, 10);
  assert.equal(drag.EDGE, 48);
});

test("a held card lifts only once the hold is over", (t) => {
  if (skip(t)) return;
  drag.endHold();
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const { heard, card, pointer } = page();
  pointer(card(1).querySelector(".obeya-bc-rank"), "pointerdown");
  assert.ok(card(1).classList.contains("obeya-holding"), "held, it wiggles first");
  t.mock.timers.tick(drag.HOLD - 1);
  pointer(card(1), "pointermove", 16, 14);
  assert.ok(!card(1).classList.contains("obeya-armed"), "no lift before the hold is over, though the hand wanders a little");
  t.mock.timers.tick(1);
  assert.ok(card(1).classList.contains("obeya-armed") && !card(1).classList.contains("obeya-holding"), "then it lifts");
  assert.deepEqual(heard, ["lift 1"]);
  pointer(card(1), "pointermove", 200, 400);
  assert.ok(card(1).classList.contains("obeya-dragging") && card(1).ownerDocument.querySelector("dialog .obeya-ghost[data-obeya-n=\"1\"]"), "a light copy follows the pointer");
  pointer(card(1), "pointerup", 200, 400);
  assert.deepEqual(heard, ["lift 1", "over 1", "drop 1", "end 1"]);
  assert.ok(!card(1).ownerDocument.querySelector(".obeya-ghost"), "the copy goes");
});

test("a hand that moves past the slop before the hold is over ends it", (t) => {
  if (skip(t)) return;
  drag.endHold();
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const { heard, card, pointer } = page();
  pointer(card(2).querySelector(".obeya-bc-rank"), "pointerdown");
  pointer(card(2), "pointermove", 10 + drag.SLOP + 1, 10);
  assert.ok(!card(2).classList.contains("obeya-holding"), "the hold ended");
  t.mock.timers.tick(drag.HOLD * 2);
  assert.ok(!card(2).classList.contains("obeya-armed"), "and nothing lifts later");
  assert.deepEqual(heard, []);
});

test("a press on the arrows, a Ctrl-press and a second pointer never hold", (t) => {
  if (skip(t)) return;
  drag.endHold();
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const { card, pointer } = page();
  pointer(card(1).querySelector(".obeya-bc-btn"), "pointerdown");
  assert.ok(!card(1).classList.contains("obeya-holding"), "the arrows are presses");
  pointer(card(1).querySelector(".obeya-bc-title"), "pointerdown", 10, 10, 1, { ctrl: true });
  assert.ok(!card(1).classList.contains("obeya-holding"), "a Ctrl-press is a menu");
  pointer(card(1).querySelector(".obeya-bc-title"), "pointerdown", 10, 10, 1);
  pointer(card(2).querySelector(".obeya-bc-title"), "pointerdown", 10, 10, 2);
  assert.ok(card(1).classList.contains("obeya-holding") && !card(2).classList.contains("obeya-holding"), "one hold at a time");
});

test("a new drawing that takes the card away ends its hold, and its drag", (t) => {
  if (skip(t)) return;
  drag.endHold();
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const { d, heard, card, pointer } = page();
  const one = card(1);
  pointer(one.querySelector(".obeya-bc-rank"), "pointerdown");
  one.remove();
  drag.settleDrag();
  assert.ok(!one.classList.contains("obeya-holding"), "the hold ends with the drawing");
  t.mock.timers.tick(drag.HOLD * 2);
  assert.ok(!one.classList.contains("obeya-armed"), "it never lifts");
  const two = card(2);
  pointer(two.querySelector(".obeya-bc-rank"), "pointerdown");
  t.mock.timers.tick(drag.HOLD);
  pointer(two, "pointermove", 200, 400);
  assert.ok(d.querySelector(".obeya-ghost"), "lifted and carried");
  two.remove();
  drag.settleDrag();
  assert.ok(!d.querySelector(".obeya-ghost, .obeya-armed, .obeya-dragging"), "the drag ends with the drawing");
  pointer(two, "pointerup", 200, 400);
  assert.deepEqual(heard, ["lift 2", "over 2", "end 2"], "and nothing is dropped");
});

test("a completed hold is not also a click, even one a task later; the next press is", (t) => {
  if (skip(t)) return;
  drag.endHold();
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const { card, pointer } = page();
  let clicks = 0;
  const title = card(1).querySelector(".obeya-bc-title");
  title.addEventListener("click", () => clicks++);
  pointer(title, "pointerdown");
  t.mock.timers.tick(drag.HOLD);
  pointer(title, "pointerup");
  title.click();
  assert.equal(clicks, 0, "the hold's click is swallowed");
  pointer(title, "pointerdown");
  pointer(title, "pointerup");
  title.click();
  assert.equal(clicks, 1, "a plain press is a click again");
});

test("a mouse that comes back with no button down ends the hold", (t) => {
  if (skip(t)) return;
  drag.endHold();
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const { card, pointer } = page();
  pointer(card(1).querySelector(".obeya-bc-title"), "pointerdown", 10, 10, 1, { kind: "mouse" });
  pointer(card(1), "pointermove", 12, 10, 1, { kind: "mouse", buttons: 0 });
  t.mock.timers.tick(drag.HOLD * 2);
  assert.ok(!card(1).classList.contains("obeya-armed") && !card(1).classList.contains("obeya-holding"));
});

test("let go where it already is, a unit is in place; anywhere else it is not", (t) => {
  if (skip(t)) return;
  const units = [{ key: "e436", ns: [437, 451] }, { key: "t455", ns: [455] }, { key: "t456", ns: [456] }];
  assert.equal(drag.inPlace(units, "t455", "t456"), true, "before the unit right after it");
  assert.equal(drag.inPlace(units, "t456", null), true, "the last unit at the end");
  assert.equal(drag.inPlace(units, "t456", "t455"), false, "before the one above it");
  assert.equal(drag.inPlace(units, "e436", null), false, "the first unit at the end");
  assert.equal(drag.inPlace(units, "t457", null), false, "a unit of another column");
});

test("the drop line shows before the unit under the pointer's half, never on the lifted one", (t) => {
  if (skip(t)) return;
  const { d, card } = page();
  const list = d.querySelector(".obeya-board-list");
  d.elementFromPoint = () => list;
  const H = d.defaultView.HTMLElement.prototype;
  H.getBoundingClientRect = function () {
    const i = [...(this.parentElement?.children ?? [])].indexOf(this);
    return { top: 100 + 70 * i, bottom: 170 + 70 * i, left: 0, right: 300, width: 300, height: 70, x: 0, y: 100 + 70 * i };
  };
  Object.defineProperty(H, "offsetHeight", { configurable: true, get() { return 70; } });
  const ask = { keyOf: (n) => "t" + n, refuses: () => false };
  const sheet = d.getElementById("obeya-sheet");
  assert.deepEqual(drag.aimAt(sheet, 0, 110, "t2", ask), { ri: 2, before: "t1" });
  assert.ok(card(1).classList.contains("obeya-drop-before"));
  assert.deepEqual(drag.aimAt(sheet, 0, 110, "t1", ask), { ri: 2, before: "t2" }, "the lifted card is skipped");
  assert.ok(!card(1).classList.contains("obeya-drop-before"), "and carries no line");
  assert.deepEqual(drag.aimAt(sheet, 0, 900, "t1", ask), { ri: 2, before: null });
  assert.ok(list.classList.contains("obeya-drop-end"));
  assert.equal(drag.aimAt(sheet, 0, 110, "e9", { keyOf: ask.keyOf, refuses: () => true }), null, "a column that refuses shows no place");
  assert.ok(!d.querySelector(".obeya-drop-before, .obeya-drop-end"));
});

// A page shut while a press is held (a frame taken away, the oracle's
// window closed once a scenario is counted): the hold's second runs out on
// no page, and lifts nothing, drops nothing and throws nothing.
test("a hold whose page is shut before its second is over lifts nothing and throws nothing", (t) => {
  if (skip(t)) return;
  drag.endHold();
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const { w, heard, card, pointer } = page();
  pointer(card(1).querySelector(".obeya-bc-rank"), "pointerdown");
  w.close();
  assert.doesNotThrow(() => t.mock.timers.tick(drag.HOLD + 1));
  assert.doesNotThrow(() => drag.endHold());
  assert.deepEqual(heard.filter((h) => /^(lift|drop)/.test(h)), [], "nothing lifts or drops on a shut page");
});

test("a lifted card whose page is shut is put back without a throw and drops nothing", (t) => {
  if (skip(t)) return;
  drag.endHold();
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const { w, heard, card, pointer } = page();
  pointer(card(1).querySelector(".obeya-bc-rank"), "pointerdown");
  t.mock.timers.tick(drag.HOLD);
  assert.deepEqual(heard, ["lift 1"]);
  w.close();
  assert.doesNotThrow(() => drag.endHold());
  assert.deepEqual(heard.filter((h) => h.startsWith("drop")), [], "no drop on a shut page");
});
