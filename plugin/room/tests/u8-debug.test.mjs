// A ticket's debug output: the press only where the setting is on, the
// annex's text shown as text, Copy and the two downloads, and filing it
// for someone who may, with its question, its confirmation and its link.
// The page is the oracle's jsdom (u8-page.mjs).
import test from "node:test";
import assert from "node:assert/strict";
import { openPage, part, windowOr } from "./u8-page.mjs";

const OUT = {
  title: "Debug output of acme-web #431",
  text: "Debug output of acme-web #431\nRead at 2026-12-09T10:00:00Z. Times are UTC.\n<b>not markup</b>\n",
  flow: "Debug output of acme-web #431\nYour chat log is left out.\n",
  markdown: "# Debug output of acme-web #431\n",
  jsonl: '{"at":"2026-12-09T10:00:00Z","who":"ana","kind":"message"}\n',
  report: { can: true, repo: "tehas-app/tehas-annex-obeya", private: true },
};

/** The annex's answers to the output's four reads: one form an answer. */
const FORMS = ["text", "flow", "markdown", "jsonl"];
function answers(out, capped = false) {
  const { title, report } = out;
  return Object.fromEntries(FORMS.map((f) => ["GET /t/431/debug?form=" + f, { body: { title, [f]: out[f], capped, report } }]));
}

async function mounted(experimental, out = OUT, more = {}, store = {}) {
  const page = await openPage({ ...answers(out), ...more }, { experimental, toured: true, canFile: true, ...store });
  const debug = await part("debug");
  debug.mountDebug(page.ctx);
  await page.settled();
  return { ...page, debug };
}

async function opened(p) {
  p.debug.openDebug(p.ctx, 431);
  await p.settled();
  return p.$("dialog.obeya-debug");
}

test("the press is there only while the setting is on", async (t) => {
  if (!windowOr(t)) return;
  const off = await mounted(false);
  assert.equal(off.debug.debugPress(off.ctx, 431), null);
  assert.equal(await off.debug.debugOn(off.ctx), false);
  const on = await mounted(true);
  const b = on.debug.debugPress(on.ctx, 431);
  assert.ok(b && b.classList.contains("obeya-btn") && b.classList.contains("obeya-debug-btn") && b.textContent === "Debug output" && b.type === "button");
  b.click();
  await on.settled();
  assert.ok(on.$("dialog.obeya-debug").open, "it opens the output");
  assert.ok(on.asks.some((a) => a.method === "GET" && a.path === "/t/431/debug?form=text"));
});

test("the output is the annex's text, read only, to copy and download, and closing removes it", async (t) => {
  if (!windowOr(t)) return;
  const p = await mounted(true);
  const dlg = await opened(p);
  assert.ok(dlg.classList.contains("obeya-sheet") && dlg.classList.contains("obeya-wide"));
  const area = dlg.querySelector(".obeya-debug-text");
  assert.equal(area.tagName, "TEXTAREA");
  assert.ok(area.readOnly);
  assert.equal(area.value, OUT.text, "as the annex said it");
  assert.equal(dlg.querySelector("b"), null, "never as markup");
  dlg.querySelector(".obeya-debug-copy").click();
  assert.deepEqual(p.copied, [OUT.text], "Copy copies the whole text");
  const md = dlg.querySelector("a.obeya-debug-md"), jl = dlg.querySelector("a.obeya-debug-jsonl");
  assert.equal(md.download, "acme-web-431-debug.md");
  assert.ok(md.href.startsWith("data:text/markdown"));
  assert.equal(decodeURIComponent(md.href.split(",").slice(1).join(",")), OUT.markdown);
  assert.equal(jl.download, "acme-web-431-debug.jsonl");
  assert.equal(decodeURIComponent(jl.href.split(",").slice(1).join(",")), OUT.jsonl);
  assert.equal(md.getAttribute("aria-disabled"), null);
  assert.equal(dlg.querySelector(".obeya-debug-file").hidden, false, "filing offered to someone who may");
  dlg.querySelector(".obeya-close").click();
  assert.equal(p.$("dialog.obeya-debug"), null, "closed, it is gone");
  assert.equal(p.route(), "/");
});

test("filing is not offered to someone who may not, and Copy still is", async (t) => {
  if (!windowOr(t)) return;
  const p = await mounted(true, { ...OUT, report: { can: false } });
  const dlg = await opened(p);
  assert.equal(dlg.querySelector(".obeya-debug-file").hidden, true);
  const cp = dlg.querySelector(".obeya-debug-copy");
  assert.ok(!cp.hidden && !cp.disabled);
});

test("an output that cannot be read says so and offers nothing", async (t) => {
  if (!windowOr(t)) return;
  const p = await mounted(true, undefined, { "GET /t/431/debug?form=text": { status: 0 } });
  const dlg = await opened(p);
  assert.equal(dlg.querySelector(".obeya-sheet-meta").textContent, "Cannot read the factory now.");
  assert.ok(dlg.querySelector(".obeya-debug-copy").disabled);
  assert.ok(dlg.querySelector(".obeya-debug-file").hidden);
});

for (const withChat of [true, false]) {
  test("filing asks what was expected, says where it goes, and links the issue" + (withChat ? "" : ", the chat log left out"), async (t) => {
    if (!windowOr(t)) return;
    const p = await mounted(true, OUT, {
      "POST /t/431/report": () => ({ body: { number: 901, url: "https://example.com/tehas-app/tehas-annex-obeya/issues/901", repo: "tehas-app/tehas-annex-obeya" } }),
    });
    const dlg = await opened(p);
    dlg.querySelector(".obeya-debug-file").click();
    const form = dlg.querySelector("form.obeya-debug-form");
    assert.equal(form.hidden, false);
    const title = form.querySelector("input[name=title]"), expected = form.querySelector("textarea[name=expected]");
    const instead = form.querySelector("textarea[name=instead]"), chat = form.querySelector("input[name=chat]");
    assert.equal(title.value, OUT.title);
    assert.ok(expected.required && expected.closest("label").textContent.includes("What did you expect to happen?"));
    assert.ok(!instead.required && instead.closest("label").textContent.includes("What happened instead?"));
    assert.ok(chat.checked && chat.closest("label").textContent.includes("Include my chat log"));
    assert.ok(form.textContent.includes("tehas-app/tehas-annex-obeya") && !form.querySelector("select"));
    const confirm = dlg.querySelector(".obeya-debug-confirm");
    form.dispatchEvent(new p.w.Event("submit", { cancelable: true }));
    assert.ok(!form.hidden && confirm.hidden, "without what was expected it goes no further");
    expected.value = "It goes on";
    chat.checked = withChat;
    form.dispatchEvent(new p.w.Event("submit", { cancelable: true }));
    await p.settled();
    assert.ok(form.hidden && !confirm.hidden);
    assert.equal(confirm.querySelector(".obeya-debug-public").textContent, "tehas-app/tehas-annex-obeya is private: only people with access to it can read the issue.");
    assert.equal(confirm.querySelector(".obeya-debug-chat").textContent, withChat ? "Your chat log goes in with the ticket's flow." : "Your chat log is left out: only the ticket's flow goes in.");
    assert.equal(confirm.querySelector(".obeya-debug-body").value, withChat ? OUT.text : OUT.flow);
    const go = dlg.querySelector(".obeya-debug-go");
    go.click();
    assert.ok(go.getAttribute("aria-busy") === "true" && go.disabled, "busy while filing");
    await p.settled();
    const ask = p.asks.find((a) => a.path === "/t/431/report");
    assert.equal(ask.method, "POST");
    assert.deepEqual(JSON.parse(ask.body), { title: OUT.title, expected: "It goes on", instead: "", body: withChat ? OUT.text : OUT.flow });
    const link = dlg.querySelector(".obeya-debug-said a.obeya-debug-link");
    assert.equal(link.textContent, "Open issue #901");
    assert.equal(link.href, "https://example.com/tehas-app/tehas-annex-obeya/issues/901");
    assert.ok(dlg.querySelector(".obeya-debug-said").textContent.startsWith("Filed in tehas-app/tehas-annex-obeya. "));
  });
}

test("each form is its own read, asked once, so no answer is past what the relay passes on", async (t) => {
  if (!windowOr(t)) return;
  const p = await mounted(true);
  const dlg = await opened(p);
  const got = (f) => p.asks.filter((a) => a.path === "/t/431/debug?form=" + f).length;
  assert.deepEqual(FORMS.map(got), [1, 0, 1, 1], "the text and the two downloads; the flow only when filed without the log");
  assert.equal(p.asks.filter((a) => a.path === "/t/431/debug").length, 0, "never every form in one answer");
  dlg.querySelector(".obeya-debug-file").click();
  dlg.querySelector("textarea[name=expected]").value = "x";
  dlg.querySelector("input[name=chat]").checked = false;
  const form = dlg.querySelector("form.obeya-debug-form");
  form.dispatchEvent(new p.w.Event("submit", { cancelable: true }));
  await p.settled();
  dlg.querySelector(".obeya-debug-confirm .obeya-btn").click();
  form.dispatchEvent(new p.w.Event("submit", { cancelable: true }));
  await p.settled();
  assert.deepEqual(FORMS.map(got), [1, 1, 1, 1], "a form read is kept");
  assert.equal(dlg.querySelector(".obeya-debug-body").value, OUT.flow);
});

test("an output longer than one answer is shown as far as it came, and says the rest is left out", async (t) => {
  if (!windowOr(t)) return;
  const page = await openPage(answers(OUT, true), { experimental: true, toured: true, canFile: true });
  const debug = await part("debug");
  debug.mountDebug(page.ctx);
  const p = { ...page, debug };
  const dlg = await opened(p);
  assert.equal(dlg.querySelector(".obeya-debug-text").value, OUT.text);
  assert.equal(
    dlg.querySelector(".obeya-sheet-meta").textContent,
    "As it was read, oldest first. Only your own chats are in it. It is longer than the room can show: the rest is left out.",
  );
});

test("a download whose form cannot be read is not offered, and the rest still is", async (t) => {
  if (!windowOr(t)) return;
  const p = await mounted(true, OUT, { "GET /t/431/debug?form=jsonl": { status: 0 } });
  const dlg = await opened(p);
  assert.equal(dlg.querySelector("a.obeya-debug-md").getAttribute("aria-disabled"), null);
  assert.equal(dlg.querySelector("a.obeya-debug-jsonl").getAttribute("aria-disabled"), "true");
  assert.ok(!dlg.querySelector(".obeya-debug-copy").disabled);
});

test("a filing without the chat log whose output cannot be read says why and goes no further", async (t) => {
  if (!windowOr(t)) return;
  const p = await mounted(true, OUT, { "GET /t/431/debug?form=flow": { status: 502, body: { error: "Obeya cannot reach the factory's records just now. Try again soon." } } });
  const dlg = await opened(p);
  dlg.querySelector(".obeya-debug-file").click();
  dlg.querySelector("textarea[name=expected]").value = "x";
  dlg.querySelector("input[name=chat]").checked = false;
  const form = dlg.querySelector("form.obeya-debug-form");
  form.dispatchEvent(new p.w.Event("submit", { cancelable: true }));
  await p.settled();
  assert.ok(!form.hidden && dlg.querySelector(".obeya-debug-confirm").hidden);
  const said = dlg.querySelector(".obeya-debug-said");
  assert.equal(said.getAttribute("role"), "alert");
  assert.equal(said.textContent, "Obeya cannot reach the factory's records just now. Try again soon.");
});

test("a filing refused says the annex's reason", async (t) => {
  if (!windowOr(t)) return;
  const p = await mounted(true, OUT, { "POST /t/431/report": { status: 400, body: { error: "Say what you expected, in at most 4000 characters." } } });
  const dlg = await opened(p);
  dlg.querySelector(".obeya-debug-file").click();
  dlg.querySelector("textarea[name=expected]").value = "x";
  dlg.querySelector("form.obeya-debug-form").dispatchEvent(new p.w.Event("submit", { cancelable: true }));
  await p.settled();
  dlg.querySelector(".obeya-debug-go").click();
  await p.settled();
  const said = dlg.querySelector(".obeya-debug-said");
  assert.equal(said.getAttribute("role"), "alert");
  assert.equal(said.textContent, "Say what you expected, in at most 4000 characters.");
  assert.equal(dlg.querySelector(".obeya-debug-go").disabled, false);
});

test("the press follows the setting in the page store, with no read of its own", async (t) => {
  if (!windowOr(t)) return;
  const p = await mounted(false);
  assert.equal(p.debug.debugPress(p.ctx, 431), null, "off in the store: no press");
  p.ctx.store.state.experimental = true;
  assert.ok(p.debug.debugPress(p.ctx, 431), "on in the store: the press");
  assert.equal(await p.debug.debugOn(p.ctx), true);
  assert.ok(!p.asks.some((a) => a.path === "/state"), "the store is enough");
});

test("a row asks for the press by a document event, and hears when to ask again", async (t) => {
  if (!windowOr(t)) return;
  const page = await openPage({}, { experimental: true, toured: true, canFile: true });
  let ready = 0;
  page.d.addEventListener("room:debug-ready", () => ready++);
  const debug = await part("debug");
  debug.mountDebug(page.ctx);
  assert.equal(ready, 1, "the mount says the press can be asked for now");
  const ask = new page.w.CustomEvent("room:debug-press", { detail: { n: 431, press: null } });
  page.d.dispatchEvent(ask);
  const b = ask.detail.press;
  assert.ok(b && b.classList.contains("obeya-debug-btn") && b.textContent === "Debug output");
  page.ctx.store.state.experimental = false;
  const off = new page.w.CustomEvent("room:debug-press", { detail: { n: 431, press: null } });
  page.d.dispatchEvent(off);
  assert.equal(off.detail.press, null, "with the setting off the row gets none");
});

test("filing follows the annex's answer alone, not the right to file the factory's tickets", async (t) => {
  if (!windowOr(t)) return;
  const p = await mounted(true, OUT, {}, { canFile: false });
  const dlg = await opened(p);
  assert.equal(dlg.querySelector(".obeya-debug-file").hidden, false, "the annex says this person may report");
});

for (const url of ["javascript:alert(document.domain)", "data:text/html,<script>alert(1)</script>", "JavaScript:alert(1)", "not a url"]) {
  test("an issue address that is not http or https is never a link: " + url.slice(0, 12), async (t) => {
    if (!windowOr(t)) return;
    const p = await mounted(true, OUT, { "POST /t/431/report": { body: { number: 7, url, repo: "tehas-app/tehas-annex-obeya" } } });
    const dlg = await opened(p);
    dlg.querySelector(".obeya-debug-file").click();
    dlg.querySelector("textarea[name=expected]").value = "x";
    dlg.querySelector("form.obeya-debug-form").dispatchEvent(new p.w.Event("submit", { cancelable: true }));
    dlg.querySelector(".obeya-debug-go").click();
    await p.settled();
    assert.equal(dlg.querySelector("a.obeya-debug-link"), null, "no link");
    assert.ok(![...dlg.querySelectorAll("a[href]")].some((a) => !/^(https?:|data:(text\/markdown|application\/jsonl);charset=utf-8,)/.test(a.getAttribute("href"))), "every href is http, https or the two downloads");
    assert.equal(dlg.querySelector(".obeya-debug-said").textContent, "Filed in tehas-app/tehas-annex-obeya.");
  });
}

test("the downloads hold text the address cannot carry, and filing is still offered", async (t) => {
  if (!windowOr(t)) return;
  const p = await mounted(true, { ...OUT, markdown: "a\uD800b" });
  const dlg = await opened(p);
  const md = dlg.querySelector("a.obeya-debug-md");
  assert.ok(md.getAttribute("href").startsWith("data:text/markdown;charset=utf-8,"));
  assert.equal(md.getAttribute("aria-disabled"), null);
  assert.equal(dlg.querySelector(".obeya-debug-file").hidden, false);
});

test("a title or an answer of spaces alone is asked for again, in words", async (t) => {
  if (!windowOr(t)) return;
  const p = await mounted(true);
  const dlg = await opened(p);
  dlg.querySelector(".obeya-debug-file").click();
  const form = dlg.querySelector("form.obeya-debug-form");
  dlg.querySelector("textarea[name=expected]").value = "   ";
  form.dispatchEvent(new p.w.Event("submit", { cancelable: true }));
  const said = dlg.querySelector(".obeya-debug-said");
  assert.equal(said.getAttribute("role"), "alert");
  assert.equal(said.textContent, "Say what you expected to happen.");
  dlg.querySelector("textarea[name=expected]").value = "x";
  dlg.querySelector("input[name=title]").value = "  ";
  form.dispatchEvent(new p.w.Event("submit", { cancelable: true }));
  assert.equal(said.textContent, "Give the issue a title.");
  assert.ok(!form.hidden);
});
