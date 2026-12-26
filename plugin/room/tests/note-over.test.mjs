// A passing note lies over an open board or sheet. A modal dialog is drawn
// over any z-index, so the note is shown as a popover, raised again at each
// note, as only what is shown last lies on top. jsdom has no popover, so the
// window is given one that keeps the order things are shown in.
import test from "node:test";
import assert from "node:assert/strict";
import { openPage, windowOr } from "./u8-page.mjs";

/** The page with a note, and `top`: what is shown over the page, the last on top. */
async function page() {
  const p = await openPage({});
  // Read once the window is there, which it draws in.
  const { makeToast, readyNote } = await import(new URL("../dist/view/app.js", import.meta.url).href);
  const top = [];
  const proto = p.w.HTMLElement.prototype;
  const off = (el) => top.includes(el) && top.splice(top.indexOf(el), 1);
  proto.showPopover = function () {
    assert.equal(this.popover, "manual", "it closes nothing else and nothing closes it");
    assert.ok(!top.includes(this), "one that is shown is not shown again");
    top.push(this);
  };
  proto.hidePopover = function () {
    off(this);
  };
  const matches = proto.matches;
  proto.matches = function (s) {
    return s === ":popover-open" ? top.includes(this) : matches.call(this, s);
  };
  p.d.body.insertAdjacentHTML("beforeend", '<div class="obeya-toast" id="obeya-toast" role="status" hidden></div>');
  return { ...p, makeToast, readyNote, top, note: p.d.getElementById("obeya-toast") };
}

test("a note said while a board is open lies over it, and so does the next", async (t) => {
  if (!windowOr(t)) return;
  const { d, makeToast, top, note, settled } = await page();
  const { toast } = makeToast(d);
  const board = d.getElementById("obeya-sheet");
  toast("The first.");
  top.push(board);
  toast("That is not allowed.");
  await settled(10);
  assert.equal(top.at(-1), note);
  assert.equal(note.hidden, false);
  assert.equal(note.textContent, "That is not allowed.");
  top.push(d.getElementById("obeya-confirm"));
  toast("That is not allowed.");
  assert.equal(top.at(-1), note, "the same words again are raised too");
});

test("a browser with no popover shows the note as before", async (t) => {
  if (!windowOr(t)) return;
  const p = await page();
  p.note.showPopover = undefined;
  p.makeToast(p.d).toast("Moved.");
  await p.settled(10);
  assert.equal(p.note.hidden, false);
  assert.equal(p.note.textContent, "Moved.");
});

test("the note that a newer version is ready lies over an open board too", async (t) => {
  if (!windowOr(t)) return;
  const { d, top, readyNote } = await page();
  d.body.insertAdjacentHTML("beforeend", '<div class="obeya-reload" id="obeya-reload" role="status" hidden>A newer version is ready.</div>');
  const say = readyNote(d);
  top.push(d.getElementById("obeya-sheet"));
  say();
  assert.equal(top.at(-1), d.getElementById("obeya-reload"));
  assert.equal(top.at(-1).hidden, false);
});
