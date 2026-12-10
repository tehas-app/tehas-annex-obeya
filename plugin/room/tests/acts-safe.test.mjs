// The actions row takes no address it cannot trust: the pull request and
// the preview open only web addresses, and a filed draft's ticket is a
// ticket's number before any press goes to it.
import test from "node:test";
import assert from "node:assert/strict";
import { JSDOM, NO_WINDOW, acts, TICKETS, SLOTS, VIEWS, openPage, fixture, ok, until, settled } from "./acts-page.mjs";

const BAD = ["javascript:alert(document.cookie)", "JavaScript:alert(1)", " javascript:alert(1)", "data:text/html,<script>alert(1)</script>", "vbscript:x", "//evil.example/", "/t/1"];
const review = (href, url) => ({ ...VIEWS[424], tryIt: { url }, progress: { detail: { rows: [[{ kind: "link", href }]] } } });

test("the pull request and the preview are offered only for a web address", (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  for (const bad of BAD) {
    const ps = acts.pressesOf({ n: 424, view: review(bad, bad), tickets: TICKETS, slots: SLOTS }, false);
    assert.deepEqual(ps.filter((p) => p.t === "pr" || p.t === "preview"), [], bad + " is no link");
  }
  const rowTry = TICKETS.map((x) => (x.n === 424 ? { ...x, tryIt: { url: "javascript:alert(1)" } } : x));
  const ps = acts.pressesOf({ n: 424, view: { ...VIEWS[424], tryIt: null }, tickets: rowTry, slots: SLOTS }, false);
  assert.ok(!ps.some((p) => p.t === "preview"), "nor from the tickets' row");
  const good = acts.pressesOf({ n: 424, view: review("HTTPS://example.com/pull/454", "http://uat.example/"), tickets: TICKETS, slots: SLOTS }, false);
  assert.deepEqual(good.filter((p) => p.t === "pr" || p.t === "preview").map((p) => p.href ?? p.url), ["http://uat.example/", "HTTPS://example.com/pull/454"]);
});

test("a drawn pull request link is a web address that tells nothing of the room", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const { d, ctx } = await openPage(fixture((m, p) => (p === "/t/424/view" ? ok(review("javascript:alert(document.cookie)", "https://uat.example/")) : null)));
  const row = acts.actsRow(ctx, 424);
  d.getElementById("obeya-sheet").append(row);
  await until(() => !row.hidden);
  await settled();
  assert.equal(row.querySelector("a"), null, "no link from a script address");
  const page2 = await openPage(fixture());
  const row2 = acts.actsRow(page2.ctx, 424);
  page2.d.getElementById("obeya-sheet").append(row2);
  const a = await until(() => row2.querySelector("a"));
  assert.equal(a.href, "https://example.com/pull/454");
  assert.deepEqual(a.rel.split(" ").sort(), ["noopener", "noreferrer"]);
});

test("a filed draft's ticket that is no ticket's number gets no press", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  for (const bad of ["../releases/move", "455/../../x", -3, 0, 1.5, 1e10, "455"]) {
    const { d, ctx, asked } = await openPage(fixture((m, p) => (p === "/chats/d1" ? ok({ chat: { ticket: bad, filed: null } }) : null)), "c/d1");
    acts.mountActs(ctx);
    await until(() => asked.some(([, p]) => p === "/chats/d1"));
    await settled();
    const odd = asked.filter(([, p]) => p.startsWith("/t/") || p.startsWith("/releases/move"));
    assert.deepEqual(odd, [], JSON.stringify(bad) + " reads nothing");
    assert.ok(d.getElementById("obeya-presses").hidden);
  }
  const { asked, ctx } = await openPage(fixture((m, p) => (p === "/chats/d1" ? ok({ chat: { ticket: null, filed: 455 } }) : null)), "c/d1");
  acts.mountActs(ctx);
  await until(() => asked.some(([, p]) => p === "/t/455/view"));
  assert.ok(asked.some(([, p]) => p === "/t/455/view"), "a filed ticket's number is read");
});

test("the preview opens only a web address, in a dialog frame and a link that tell nothing of the room", async (t) => {
  if (!JSDOM) return t.skip(NO_WINDOW);
  const { d, ctx, opened } = await openPage(fixture((m, p) => (p === "/t/424/view" ? ok(review("https://example.com/pull/454", "https://uat.example/")) : null)));
  const row = acts.actsRow(ctx, 424);
  d.getElementById("obeya-sheet").append(row);
  const b = await until(() => [...row.querySelectorAll("button")].find((x) => x.textContent === "Open preview"));
  b.click();
  const full = await until(() => d.querySelector("dialog.obeya-preview[open] a.obeya-btn"));
  assert.equal(full?.getAttribute("href"), "https://uat.example/");
  assert.equal(full?.getAttribute("rel"), "noopener noreferrer");
  const frame = d.querySelector("dialog.obeya-preview[open] iframe");
  assert.ok(frame, "the dialog loads the preview in a frame");
  assert.equal(frame.getAttribute("src"), "https://uat.example/", "the frame loads the web address only");
  assert.equal(frame.getAttribute("referrerpolicy"), "no-referrer", "the frame tells the preview nothing of the room's address");
  assert.deepEqual(
    (frame.getAttribute("sandbox") ?? "missing").split(/\s+/).sort(),
    ["allow-forms", "allow-popups", "allow-same-origin", "allow-scripts"],
    "the frame is sandboxed with no more than it needs",
  );
  assert.deepEqual(opened, [], "the page's own dialog shows it, in no window of its own");
});
