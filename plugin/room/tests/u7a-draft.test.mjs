// The draft card (U7a): its pure parts, and the card drawn inside the chat
// under a window, where a press is made once, a tick is shown at once and
// sent, a plugin's links stay text, a missing seam is said, and nothing
// the part started touches the page once it is gone. The window is the
// oracle's jsdom, as the chat's own tests borrow it.
import { createRequire } from "node:module";
import test from "node:test";
import assert from "node:assert/strict";

const requireFromOracle = createRequire(new URL("../prototype/oracle/package.json", import.meta.url));
let JSDOM = null;
try {
  JSDOM = requireFromOracle("jsdom").JSDOM;
} catch {
  // Not installed: windowOr below says what that means here.
}

/** Whether the window is here to borrow; under CI it must be. @param {import("node:test").TestContext} t */
function windowOr(t) {
  if (JSDOM) return true;
  const why = "the oracle's jsdom is not installed here (npm ci --ignore-scripts in prototype/oracle)";
  if (process.env.CI) assert.fail(why + ", and under CI these tests must run");
  t.skip(why);
  return false;
}

const PAGE = `<!doctype html><html><head><base href="/app/"></head><body>
<div id="obeya-stream"></div><div id="obeya-thinking" hidden>One moment</div><textarea id="obeya-box"></textarea></body></html>`;

let w = null;
/** The window, made once, moved to `path`. @param {string} path */
function windowAt(path) {
  if (!w) {
    w = new JSDOM(PAGE, { url: "http://127.0.0.1:9/app/", pretendToBeVisual: true }).window;
    for (const k of ["window", "document", "Node", "Element", "HTMLElement", "DocumentFragment", "Text", "Comment", "SVGElement", "MutationObserver", "Event", "MouseEvent"]) globalThis[k] = w[k] ?? w;
  }
  w.history.replaceState(null, "", path);
}

// Solid reads the window as it loads, so the modules load under it.
const draftMod = () => (w || windowAt("/app/"), import(new URL("../dist/view/draft.js", import.meta.url).href));
const chatMod = () => (w || windowAt("/app/"), import(new URL("../dist/view/chat.js", import.meta.url).href));

const tick = (ms = 10) => new Promise((r) => setTimeout(r, ms));
const until = async (fn, n = 100) => {
  for (let i = 0; i < n; i++) {
    const v = fn();
    if (v) return v;
    await tick();
  }
  return fn();
};

/** A source answered by `fn(method, path, body)`, keeping what it was asked. */
function sourceBy(fn) {
  const asked = [];
  const source = {
    asked,
    request: async (method, path, body) => {
      asked.push(method + " " + path);
      const a = await fn(method, path, body === undefined ? undefined : JSON.parse(body));
      return a ? structuredClone(a) : { ok: false, status: 404, body: null };
    },
    get: (path) => source.request("GET", path),
  };
  return source;
}

const CHAT = { cid: "tsxdepcj9", helper: "Mesimarja", title: "A search box", kind: "wizard", ticket: null, draft: "open", version: 18 };
const SUBS = ["Search box in the top bar", "Find tickets by their words", "Show the best matches first"].map((title) => ({ title, body: "## What\n\n" + title + ".\n\n## Done when\n\n- It works.", on: true }));
const DRAFT = { kind: "idea", title: "A search box", body: "What: A search box.\n\nDone when: it works the way you described.", epic: null, split: true, subs: SUBS, filed: null };
const LINES = [
  { seq: 8, at: 1, who: "helper", text: "This is more than one piece of work." },
  { seq: 9, at: 1, who: "helper", text: "", draft: DRAFT },
];

/** The chat and the draft mounted on `source`; the toasts kept. */
async function mountBoth(source, store = { login: "alice", phase: "ready", needs: [] }) {
  const chat = await chatMod();
  const draft = await draftMod();
  const toasts = [];
  const ctx = { document: w.document, store: { state: store, actions: { patch: () => undefined } }, source, toast: (x) => toasts.push(x), confirm: async () => false };
  chat.mountChat(ctx);
  await draft.mountDraftWith(ctx, chatMod);
  return { chat, draft, toasts, ctx };
}

// ---- Pure parts ----

test("the file press counts the issues filed: a parent with its sub-tickets, or only those joining an epic", async (t) => {
  if (!windowOr(t)) return;
  const { fileLabel } = await draftMod();
  assert.equal(fileLabel(null, 0), "File the ticket");
  assert.equal(fileLabel(null, 3), "File 4 tickets");
  assert.equal(fileLabel(430, 3), "File 3 tickets");
  assert.equal(fileLabel(430, 2), "File 2 tickets");
  assert.equal(fileLabel(430, 1), "File the ticket");
  assert.equal(fileLabel(430, 0), "File the ticket");
});

test("a draft is read whole or not at all", async (t) => {
  if (!windowOr(t)) return;
  const { readDraft } = await draftMod();
  assert.deepEqual(readDraft(DRAFT)?.subs.length, 3);
  assert.equal(readDraft(null), null);
  assert.equal(readDraft({ ...DRAFT, subs: "three" }), null);
  assert.equal(readDraft({ ...DRAFT, subs: [{ title: 1, on: true }] }), null);
  assert.equal(readDraft({ ...DRAFT, epic: "430" }), null);
  assert.equal(readDraft({ ...DRAFT, epic: -1 }), null);
  assert.equal(readDraft({ ...DRAFT, split: true, subs: [] })?.split, false, "nothing to split is kept as one");
  assert.equal(readDraft({ ...DRAFT, shaped: { labels: ["Spec interview"] } })?.shaped, "Shaped with Spec interview");
  assert.equal(readDraft({ ...DRAFT, shaped: { labels: [] } })?.shaped, null);
});

test("the card says who asked, what shaped it, and counts the ticks laid over the draft", async (t) => {
  if (!windowOr(t)) return;
  const { cardOf, readDraft } = await draftMod();
  const d = readDraft({ ...DRAFT, epic: 430, shaped: { labels: ["Spec interview"] } });
  const c = cardOf(d, "alice");
  assert.equal(c.head, "Asked by @alice · not filed yet · Shaped with Spec interview");
  assert.equal(c.left, "  part of #430");
  assert.equal(c.file, "File 3 tickets");
  assert.equal(c.splitHead, "Split into 3 sub-tickets");
  assert.match(c.why, /filed under epic #430, in this order\.$/);
  assert.equal(c.links, false, "a shaped draft's links are text");
  const ticked = cardOf(d, "alice", { split: true, subs: [true, false, false] });
  assert.equal(ticked.file, "File the ticket");
  assert.equal(ticked.splitHead, "Split into 1 sub-ticket");
  const one = cardOf(d, "", { split: false, subs: [true, true, true] });
  assert.equal(one.file, "File the ticket");
  assert.equal(one.toggle, "Split it again");
  assert.equal(one.head, "Not filed yet · Shaped with Spec interview", "no login, no name guessed");
  assert.equal(cardOf(readDraft({ ...DRAFT, kind: "problem" }), "alice").problem, true);
});

test("only the chat's last draft is shown, and only while its draft is open", async (t) => {
  if (!windowOr(t)) return;
  const { cardShown } = await draftMod();
  const lines = [{ seq: 3, draft: {} }, { seq: 5 }, { seq: 7, draft: {} }];
  assert.equal(cardShown(7, { draft: "open" }, lines), true);
  assert.equal(cardShown(3, { draft: "open" }, lines), false);
  assert.equal(cardShown(7, { draft: "kept" }, lines), false);
  assert.equal(cardShown(7, {}, lines), true, "a chat that does not say shows its line's card");
  assert.equal(cardShown(7, null, lines), false);
});

test("a draft call sent with a stale version is sent once more with the annex's", async (t) => {
  if (!windowOr(t)) return;
  const { draftCall, refusalOf, mayHaveActed } = await draftMod();
  const versions = [];
  const source = sourceBy((m, p, b) => {
    versions.push(b.version);
    return versions.length < 3 ? { ok: false, status: 409, body: { error: "The chat changed.", stale: true, version: 20 + versions.length } } : null;
  });
  const a = await draftCall(source, "PATCH", "/chats/x/draft", { split: true }, 18);
  assert.deepEqual(versions, [18, 21], "tried twice, no more");
  assert.equal(refusalOf(a), "The chat changed.");
  assert.equal(refusalOf({ ok: false, status: 0, body: null }), "Cannot read the factory now.");
  assert.equal(mayHaveActed({ ok: false, status: 502, body: null }), true);
  assert.equal(mayHaveActed({ ok: false, status: 409, body: null }), false);
});

// ---- Under a window ----

test("the draft card is drawn in the chat with its split, and a tick is shown at once and sent", async (t) => {
  if (!windowOr(t)) return;
  windowAt("/app/c/tsxdepcj9");
  let draft = DRAFT;
  const sent = [];
  const source = sourceBy((m, p, b) => {
    if (m === "GET" && p === "/chats/tsxdepcj9") return { ok: true, status: 200, body: { chat: CHAT, lines: [LINES[0], { ...LINES[1], draft }], busy: false } };
    if (m === "PATCH" && p === "/chats/tsxdepcj9/draft") {
      sent.push(b);
      draft = { ...draft, split: b.split, subs: draft.subs.map((s, i) => ({ ...s, on: b.subs[i] })) };
      return { ok: true, status: 200, body: { draft, version: 19 } };
    }
  });
  await mountBoth(source);
  const file = await until(() => w.document.querySelector(".obeya-draft .obeya-btn.obeya-primary"));
  assert.equal(file.textContent, "File 4 tickets");
  assert.equal(w.document.querySelectorAll(".obeya-draft .obeya-subs > li").length, 3);
  assert.match(w.document.querySelector(".obeya-draft-head").textContent, /Asked by @alice · not filed yet$/);
  assert.ok(w.document.querySelector(".obeya-draft-body").textContent.includes("What: A search box."));
  assert.ok([...w.document.querySelectorAll(".obeya-sub-text")].every((x) => !x.open && x.querySelector("summary").textContent === "What and Done when"));
  const box = w.document.querySelectorAll(".obeya-draft .obeya-subs input[type=checkbox]")[2];
  box.checked = false;
  box.dispatchEvent(new w.Event("change"));
  assert.equal(w.document.querySelector(".obeya-draft .obeya-btn.obeya-primary").textContent, "File 3 tickets", "shown at once");
  await until(() => sent.length && source.asked.filter((x) => x === "GET /chats/tsxdepcj9").length >= 2);
  assert.deepEqual(sent, [{ split: true, subs: [true, true, false], version: 18 }]);
  const now = await until(() => w.document.querySelector(".obeya-draft .obeya-subs > li:nth-child(3) .obeya-off"));
  assert.ok(now, "drawn again from the annex's draft");
  assert.equal(w.document.querySelector(".obeya-draft .obeya-btn.obeya-primary").textContent, "File 3 tickets");
});

test("filing is one press: busy at once, never sent twice, and the card goes once filed", async (t) => {
  if (!windowOr(t)) return;
  windowAt("/app/c/tsxdepcj9");
  let filed = null;
  let answer;
  const source = sourceBy(async (m, p) => {
    if (m === "GET" && p === "/chats/tsxdepcj9") return { ok: true, status: 200, body: { chat: CHAT, lines: [LINES[0], { ...LINES[1], draft: { ...DRAFT, filed } }], busy: false } };
    if (m === "POST" && p === "/chats/tsxdepcj9/draft/file") {
      await new Promise((r) => (answer = r));
      filed = { number: 442, subs: [443, 444, 445] };
      return { ok: true, status: 200, body: { number: 442, subs: [443, 444, 445], version: 22 } };
    }
    if (m === "GET" && p === "/state") return { ok: true, status: 200, body: { login: "alice", chats: [], commands: [], needs: [] } };
  });
  await mountBoth(source);
  await until(() => w.document.querySelector(".obeya-draft"));
  await tick(50);
  const file = w.document.querySelector(".obeya-draft .obeya-btn.obeya-primary");
  file.click();
  assert.equal(file.getAttribute("aria-busy"), "true");
  assert.equal(file.textContent, "Filing…");
  assert.equal(file.disabled, true);
  file.dispatchEvent(new w.MouseEvent("click"));
  await until(() => answer);
  assert.equal(source.asked.filter((x) => x.endsWith("/draft/file")).length, 1, "one press, one filing");
  answer();
  await until(() => !w.document.querySelector(".obeya-draft"));
  assert.equal(w.document.querySelector(".obeya-draft"), null, "a filed draft draws no card");
  assert.equal(source.asked.filter((x) => x.endsWith("/draft/file")).length, 1);
});

test("a filing the annex refuses is offered again; one whose answer was lost stays greyed", async (t) => {
  if (!windowOr(t)) return;
  windowAt("/app/c/tsxdepcj9");
  const answers = [{ ok: false, status: 403, body: { error: "You cannot file tickets for this factory." } }, { ok: false, status: 0, body: null }];
  const source = sourceBy((m, p) => {
    if (m === "GET" && p === "/chats/tsxdepcj9") return { ok: true, status: 200, body: { chat: CHAT, lines: LINES, busy: false } };
    if (p.endsWith("/draft/file")) return answers.shift();
  });
  const { toasts } = await mountBoth(source);
  const btn = () => w.document.querySelector(".obeya-draft .obeya-btn.obeya-primary");
  (await until(btn)).click();
  await until(() => toasts.length === 1 && !btn().disabled);
  assert.deepEqual(toasts, ["You cannot file tickets for this factory."]);
  assert.equal(btn().disabled, false, "refused: offered again");
  assert.equal(btn().textContent, "File 4 tickets");
  btn().click();
  await until(() => toasts.length === 2);
  await tick(50);
  assert.equal(toasts[1], "Cannot read the factory now.");
  assert.equal(btn().disabled, true, "lost: not offered again");
  btn().click();
  await tick(30);
  assert.equal(source.asked.filter((x) => x.endsWith("/draft/file")).length, 2);
});

test("Keep as draft keeps it, and the card goes once the chat says it is kept", async (t) => {
  if (!windowOr(t)) return;
  windowAt("/app/c/tsxdepcj9");
  let state = "open";
  const source = sourceBy((m, p) => {
    if (m === "GET" && p === "/chats/tsxdepcj9") return { ok: true, status: 200, body: { chat: { ...CHAT, draft: state }, lines: LINES, busy: false } };
    if (m === "POST" && p === "/chats/tsxdepcj9/draft/keep") {
      state = "kept";
      return { ok: true, status: 200, body: { version: 20 } };
    }
  });
  await mountBoth(source);
  await until(() => w.document.querySelector(".obeya-draft"));
  await tick(50);
  const keep = await until(() => [...w.document.querySelectorAll(".obeya-draft .obeya-btn")].find((b) => b.textContent === "Keep as draft"));
  keep.click();
  assert.equal(keep.disabled, true);
  await until(() => w.document.querySelector(".obeya-draft")?.hidden);
  assert.equal(w.document.querySelector(".obeya-draft").hidden, true);
  assert.equal(source.asked.filter((x) => x.endsWith("/draft/keep")).length, 1);
});

test("Change it puts the ask in the box", async (t) => {
  if (!windowOr(t)) return;
  windowAt("/app/c/tsxdepcj9");
  const source = sourceBy((m, p) => (m === "GET" && p === "/chats/tsxdepcj9" ? { ok: true, status: 200, body: { chat: CHAT, lines: LINES, busy: false } } : null));
  await mountBoth(source);
  const change = await until(() => [...w.document.querySelectorAll(".obeya-draft .obeya-btn")].find((b) => b.textContent === "Change it"));
  change.click();
  assert.equal(w.document.getElementById("obeya-box").value, "Change the ticket: ");
});

test("a turn a plugin shaped shows its links as the text written, and its draft names it", async (t) => {
  if (!windowOr(t)) return;
  windowAt("/app/c/tsxdepcj9");
  const lines = [
    { seq: 2, at: 1, who: "helper", text: "It is written as [the spec guide](https://example.org/spec-guide) asks.", shaped: ["Spec interview"] },
    { seq: 3, at: 1, who: "helper", text: "", draft: { ...DRAFT, split: false, subs: [], body: "See [this](https://example.org/x).", shaped: { skills: [], labels: ["Spec interview"] } } },
  ];
  const source = sourceBy((m, p) => (m === "GET" && p === "/chats/tsxdepcj9" ? { ok: true, status: 200, body: { chat: CHAT, lines, busy: false } } : null));
  await mountBoth(source);
  const head = await until(() => w.document.querySelector(".obeya-draft-head"));
  await tick();
  const said = w.document.querySelector('.obeya-say[data-obeya-seq="2"] .obeya-msg');
  assert.ok(said.textContent.includes("[the spec guide](https://example.org/spec-guide)"));
  assert.equal(said.querySelector("a[href^='http']"), null);
  assert.match(head.textContent.trim(), /· Shaped with Spec interview$/);
  assert.ok(w.document.querySelector(".obeya-draft-body").textContent.includes("[this](https://example.org/x)"));
  assert.equal(w.document.querySelector(".obeya-draft-body a[href^='http']"), null);
  assert.equal(w.document.querySelector(".obeya-draft .obeya-btn.obeya-primary").textContent, "File the ticket");
});

test("a draft that does not read says so, and the annex's text is never markup", async (t) => {
  if (!windowOr(t)) return;
  windowAt("/app/c/tsxdepcj9");
  const lines = [
    { seq: 2, at: 1, who: "helper", text: "", draft: { kind: "idea" } },
    { seq: 3, at: 1, who: "helper", text: "", draft: { ...DRAFT, title: "<img src=x onerror=alert(1)>", subs: [{ title: "<b>bold</b>", body: "<script>x</script>", on: true }] } },
  ];
  const source = sourceBy((m, p) => (m === "GET" && p === "/chats/tsxdepcj9" ? { ok: true, status: 200, body: { chat: CHAT, lines, busy: false } } : null));
  await mountBoth(source);
  await until(() => w.document.querySelector(".obeya-draft"));
  assert.ok(w.document.getElementById("obeya-stream").textContent.includes("This draft could not be read."));
  const card = w.document.querySelector(".obeya-draft");
  assert.equal(card.querySelector("img, script, .obeya-subs b"), null);
  assert.equal(card.querySelector("h3").textContent, "<img src=x onerror=alert(1)>");
});

test("a missing seam of the chat is said; present seams are each handed once", async (t) => {
  if (!windowOr(t)) return;
  windowAt("/app/");
  const draft = await draftMod();
  const toasts = [];
  const ctx = { document: w.document, store: { state: { login: "alice", phase: "ready", needs: [] }, actions: { patch: () => undefined } }, source: sourceBy(() => null), toast: (x) => toasts.push(x), confirm: async () => false };
  const errors = [];
  const was = console.error;
  console.error = (...a) => errors.push(a.join(" "));
  try {
    await draft.mountDraftWith(ctx, async () => ({}));
  } finally {
    console.error = was;
  }
  assert.deepEqual(toasts, ["The draft card is not there."]);
  assert.match(errors.join("\n"), /linePart, chatNow/);
  const handed = [];
  await draft.mountDraftWith(ctx, async () => ({ linePart: (f) => handed.push(f), chatNow: () => ({ chat: null, lines: [], busy: false }), reloadChat: async () => undefined, readWorld: async () => undefined, useChat: () => ({ state: { rev: 0 } }) }));
  assert.deepEqual(handed, ["draft", "shaped"]);
  assert.equal(toasts.length, 1, "nothing more said");
  draft.unmountDraft();
});

test("once the part is gone, an answer still out touches nothing", async (t) => {
  if (!windowOr(t)) return;
  windowAt("/app/c/tsxdepcj9");
  let answer;
  const source = sourceBy(async (m, p) => {
    if (m === "GET" && p === "/chats/tsxdepcj9") return { ok: true, status: 200, body: { chat: CHAT, lines: LINES, busy: false } };
    if (p.endsWith("/draft/file")) {
      await new Promise((r) => (answer = r));
      return { ok: false, status: 409, body: { error: "This draft is being filed." } };
    }
  });
  const { draft, toasts } = await mountBoth(source);
  await until(() => w.document.querySelector(".obeya-draft"));
  await tick(50);
  const file = w.document.querySelector(".obeya-draft .obeya-btn.obeya-primary");
  file.click();
  await until(() => answer);
  const reads = source.asked.filter((x) => x === "GET /chats/tsxdepcj9").length;
  draft.unmountDraft();
  answer();
  await tick(50);
  assert.deepEqual(toasts, [], "nothing said");
  assert.equal(source.asked.filter((x) => x === "GET /chats/tsxdepcj9").length, reads, "the chat is not read again");
  assert.equal(file.textContent, "Filing…", "the card is not touched");
  assert.deepEqual(draft.useDraft().state.filing, [], "the presses are forgotten");
  file.click();
  await tick(20);
  assert.equal(source.asked.filter((x) => x.endsWith("/draft/file")).length, 1, "a press after it is gone sends nothing");
});

// ---- One press at a time on a draft ----

test("File is not offered and not sent while Keep as draft is out", async (t) => {
  if (!windowOr(t)) return;
  windowAt("/app/c/tsxdepcj9");
  let answer;
  const source = sourceBy(async (m, p) => {
    if (m === "GET" && p === "/chats/tsxdepcj9") return { ok: true, status: 200, body: { chat: CHAT, lines: LINES, busy: false } };
    if (m === "POST" && p === "/chats/tsxdepcj9/draft/keep") {
      await new Promise((r) => (answer = r));
      return { ok: false, status: 409, body: { error: "This chat changed." } };
    }
    if (m === "POST" && p === "/chats/tsxdepcj9/draft/file") return { ok: true, status: 200, body: { version: 20 } };
  });
  await mountBoth(source);
  await until(() => w.document.querySelector(".obeya-draft"));
  await tick(50);
  const btn = (label) => [...w.document.querySelectorAll(".obeya-draft .obeya-btn")].find((b) => b.textContent === label);
  btn("Keep as draft").click();
  await until(() => answer);
  const file = w.document.querySelector(".obeya-draft .obeya-btn.obeya-primary");
  assert.equal(file.disabled, true, "File is greyed while Keep is out");
  file.disabled = false;
  file.click();
  await tick(30);
  assert.equal(source.asked.filter((x) => x.endsWith("/draft/file")).length, 0, "no filing while the keep is out");
  answer();
  await until(() => !w.document.querySelector(".obeya-draft .obeya-btn.obeya-primary").disabled);
  assert.equal(w.document.querySelector(".obeya-draft .obeya-btn.obeya-primary").disabled, false, "offered again once the keep is refused");
});

test("the ticks and the split are not offered and not sent while the filing is out", async (t) => {
  if (!windowOr(t)) return;
  windowAt("/app/c/tsxdepcj9");
  let answer;
  const order = [];
  const source = sourceBy(async (m, p) => {
    if (m === "GET" && p === "/chats/tsxdepcj9") return { ok: true, status: 200, body: { chat: CHAT, lines: LINES, busy: false } };
    if (m === "POST" && p === "/chats/tsxdepcj9/draft/file") {
      order.push("file sent");
      await new Promise((r) => (answer = r));
      order.push("file answered");
      return { ok: false, status: 409, body: { error: "This draft is being filed." } };
    }
    if (m === "PATCH") {
      order.push("PATCH sent");
      return { ok: true, status: 200, body: { version: 19 } };
    }
  });
  await mountBoth(source);
  await until(() => w.document.querySelector(".obeya-draft .obeya-subs input"));
  await tick(50);
  w.document.querySelector(".obeya-draft .obeya-btn.obeya-primary").click();
  await until(() => answer);
  const boxes = [...w.document.querySelectorAll(".obeya-draft .obeya-subs input[type=checkbox]")];
  const toggle = w.document.querySelector(".obeya-draft .obeya-split-head .obeya-link");
  assert.ok(boxes.every((b) => b.disabled), "every tick is greyed while filing");
  assert.equal(toggle.disabled, true, "the split is greyed while filing");
  boxes[2].checked = false;
  boxes[2].dispatchEvent(new w.Event("change"));
  toggle.dispatchEvent(new w.MouseEvent("click"));
  await tick(50);
  assert.equal(w.document.querySelectorAll(".obeya-draft .obeya-subs input[type=checkbox]")[2].checked, true, "a tick made anyway is drawn back");
  assert.equal(w.document.querySelector(".obeya-draft .obeya-btn.obeya-primary").textContent, "Filing…");
  answer();
  await until(() => order.includes("file answered"));
  await tick(50);
  assert.deepEqual(order, ["file sent", "file answered"], "no change to the draft is sent while it is being filed");
});

test("a tick the annex refuses is drawn again from the annex's draft", async (t) => {
  if (!windowOr(t)) return;
  windowAt("/app/c/tsxdepcj9");
  const source = sourceBy((m, p) => {
    if (m === "GET" && p === "/chats/tsxdepcj9") return { ok: true, status: 200, body: { chat: CHAT, lines: LINES, busy: false } };
    if (m === "PATCH") return { ok: false, status: 409, body: { error: "This draft is being filed." } };
  });
  const { toasts } = await mountBoth(source);
  await until(() => w.document.querySelector(".obeya-draft .obeya-subs input"));
  await tick(50);
  const box = w.document.querySelectorAll(".obeya-draft .obeya-subs input[type=checkbox]")[2];
  box.checked = false;
  box.dispatchEvent(new w.Event("change"));
  assert.equal(w.document.querySelector(".obeya-draft .obeya-btn.obeya-primary").textContent, "File 3 tickets", "shown at once");
  await until(() => toasts.length && source.asked.filter((x) => x === "GET /chats/tsxdepcj9").length >= 2);
  await tick(50);
  assert.deepEqual(toasts, ["This draft is being filed."]);
  assert.equal(w.document.querySelector(".obeya-draft .obeya-btn.obeya-primary").textContent, "File 4 tickets", "the annex's draft, not the refused tick");
  assert.equal(w.document.querySelectorAll(".obeya-draft .obeya-subs .obeya-off").length, 0);
  assert.ok([...w.document.querySelectorAll(".obeya-draft .obeya-subs input[type=checkbox]")].every((b) => b.checked));
});

test("a filing or a keep the annex calls stale is not sent again for a draft that changed", async (t) => {
  if (!windowOr(t)) return;
  windowAt("/app/c/tsxdepcj9");
  const versions = [];
  let changed = false;
  const subs = () => (changed ? SUBS.map((s, i) => ({ ...s, on: i !== 2 })) : SUBS);
  const source = sourceBy((m, p, b) => {
    if (m === "GET" && p === "/chats/tsxdepcj9") return { ok: true, status: 200, body: { chat: { ...CHAT, version: changed ? 21 : 18 }, lines: [LINES[0], { ...LINES[1], draft: { ...DRAFT, subs: subs() } }], busy: false } };
    if (m === "POST") {
      versions.push(p.slice(p.lastIndexOf("/") + 1) + " " + b.version);
      changed = true;
      return { ok: false, status: 409, body: { error: "The chat changed.", stale: true, version: 21 } };
    }
  });
  const { toasts } = await mountBoth(source);
  const btn = (label) => [...w.document.querySelectorAll(".obeya-draft .obeya-btn")].find((b) => b.textContent === label);
  await until(() => btn("File 4 tickets"));
  await tick(50);
  btn("File 4 tickets").click();
  await until(() => toasts.length === 1 && btn("File 3 tickets") && !btn("File 3 tickets").disabled);
  assert.deepEqual(versions, ["file 18"], "a draft changed since it was seen is not filed");
  assert.deepEqual(toasts, ["The chat changed."]);
  assert.equal(btn("File 3 tickets").disabled, false, "the draft as it now stands is offered");
  btn("Keep as draft").click();
  await until(() => toasts.length === 2 && !btn("Keep as draft")?.disabled);
  assert.deepEqual(versions, ["file 18", "keep 21"], "a keep is answered stale and the draft is the same: not sent again, as the version did not move");
});

test("a filing answered stale is sent again only when the chat still shows the very draft drawn", async (t) => {
  if (!windowOr(t)) return;
  windowAt("/app/c/tsxdepcj9");
  const versions = [];
  let version = 18;
  const source = sourceBy((m, p, b) => {
    if (m === "GET" && p === "/chats/tsxdepcj9") return { ok: true, status: 200, body: { chat: { ...CHAT, version }, lines: LINES, busy: false } };
    if (m === "POST" && p.endsWith("/draft/file")) {
      versions.push(b.version);
      if (versions.length === 1) {
        version = 20;
        return { ok: false, status: 409, body: { error: "The chat changed.", stale: true, version: 20 } };
      }
      return { ok: false, status: 409, body: { error: "There is nothing to file in this chat." } };
    }
  });
  const { toasts } = await mountBoth(source);
  const file = await until(() => w.document.querySelector(".obeya-draft .obeya-btn.obeya-primary"));
  await tick(50);
  file.click();
  await until(() => toasts.length);
  await tick(30);
  assert.deepEqual(versions, [18, 20], "sent again with the version the chat was read at");
  assert.deepEqual(toasts, ["There is nothing to file in this chat."], "only the last answer is said");
});

test("a draft call sent once is not sent again on a stale answer", async (t) => {
  if (!windowOr(t)) return;
  const { draftCall } = await draftMod();
  const versions = [];
  const source = sourceBy((m, p, b) => {
    versions.push(b.version);
    return { ok: false, status: 409, body: { error: "The chat changed.", stale: true, version: 30 } };
  });
  const a = await draftCall(source, "POST", "/chats/x/draft/file", {}, 18, true);
  assert.deepEqual(versions, [18]);
  assert.equal(a.status, 409);
});

test("each seam of the chat is a law of its own: absent, it is named and said; all present, nothing is said", async (t) => {
  if (!windowOr(t)) return;
  windowAt("/app/");
  const draft = await draftMod();
  const all = () => ({
    linePart: () => undefined,
    chatNow: () => ({ chat: null, lines: [], busy: false }),
    reloadChat: async () => undefined,
    readWorld: async () => undefined,
    useChat: () => ({ state: { rev: 0 } }),
  });
  const mount = async (seams) => {
    const toasts = [];
    const errors = [];
    const ctx = { document: w.document, store: { state: { login: "alice", phase: "ready", needs: [] }, actions: { patch: () => undefined } }, source: sourceBy(() => null), toast: (x) => toasts.push(x), confirm: async () => false };
    const was = console.error;
    console.error = (...a) => errors.push(a.join(" "));
    try {
      await draft.mountDraftWith(ctx, async () => seams);
    } finally {
      console.error = was;
    }
    draft.unmountDraft();
    return { toasts, errors };
  };
  for (const name of ["linePart", "chatNow", "reloadChat", "readWorld", "useChat"]) {
    const seams = all();
    delete seams[name];
    const { toasts, errors } = await mount(seams);
    assert.equal(toasts.length, 1, name + " absent is said on the page");
    assert.match(errors.join("\n"), new RegExp("not there: " + name + "$"), name + " absent is named in the console");
  }
  const { toasts, errors } = await mount(all());
  assert.deepEqual([toasts, errors], [[], []], "all present: nothing said");
});

test("without the chat's reread, a filed draft says so and its press stays greyed", async (t) => {
  if (!windowOr(t)) return;
  windowAt("/app/c/tsxdepcj9");
  const source = sourceBy((m, p) => {
    if (m === "GET" && p === "/chats/tsxdepcj9") return { ok: true, status: 200, body: { chat: CHAT, lines: LINES, busy: false } };
    if (m === "POST" && p === "/chats/tsxdepcj9/draft/file") return { ok: true, status: 200, body: { number: 442, subs: [443, 444, 445], version: 22 } };
  });
  const chat = await chatMod();
  const draft = await draftMod();
  const toasts = [];
  const ctx = { document: w.document, store: { state: { login: "alice", phase: "ready", needs: [] }, actions: { patch: () => undefined } }, source, toast: (x) => toasts.push(x), confirm: async () => false };
  chat.mountChat(ctx);
  const was = console.error;
  console.error = () => undefined;
  try {
    await draft.mountDraftWith(ctx, async () => ({ ...chat, reloadChat: undefined }));
  } finally {
    console.error = was;
  }
  assert.deepEqual(toasts, ["The draft card may not follow the chat."]);
  const file = await until(() => w.document.querySelector(".obeya-draft .obeya-btn.obeya-primary"));
  await tick(50);
  file.click();
  await until(() => source.asked.some((x) => x.endsWith("/draft/file")));
  await tick(50);
  assert.equal(w.document.querySelector(".obeya-draft .obeya-btn.obeya-primary").disabled, true, "filed: not offered again");
});

test("a shaped turn turns only its own links to text, even when the chat draws its part bare in the stream", async (t) => {
  if (!windowOr(t)) return;
  windowAt("/app/");
  const draft = await draftMod();
  const d = w.document;
  const draws = new Map();
  const stream = d.createElement("div");
  d.body.append(stream);
  const ctx = { document: d, store: { state: { login: "alice", phase: "ready", needs: [] }, actions: { patch: () => undefined } }, source: sourceBy(() => null), toast: () => undefined, confirm: async () => false };
  await draft.mountDraftWith(ctx, async () => ({
    linePart: (f, draw) => draws.set(f, draw),
    chatNow: () => ({ chat: { cid: "x", version: 1 }, lines: [], busy: false }),
    reloadChat: async () => undefined,
    readWorld: async () => undefined,
    useChat: () => ({ state: { rev: 0 } }),
  }));
  const link = (text) => Object.assign(d.createElement("a"), { href: "https://example.org/g", target: "_blank", textContent: text });
  const plain = d.createElement("div");
  plain.append("See ", link("the guide"), " here.");
  stream.append(plain);
  // A shaped turn with no text, drawn bare in the stream.
  const bare = draws.get("shaped")({ seq: 3, who: "helper", text: "", shaped: ["Spec interview"] });
  stream.append(bare);
  // A shaped turn with text, drawn in its own box after its text.
  const box = d.createElement("div");
  const said = d.createElement("div");
  const strong = d.createElement("strong");
  strong.textContent = "Docs";
  const marked = Object.assign(d.createElement("a"), { href: "https://x.org/", target: "_blank" });
  marked.append(strong);
  said.append("Read ", marked);
  box.append(said, draws.get("shaped")({ seq: 4, who: "helper", text: "Read [**Docs**](https://x.org/)", shaped: ["Spec interview"] }));
  stream.append(box);
  await tick(10);
  assert.ok(plain.querySelector("a"), "a turn no plugin shaped keeps its link");
  assert.equal(plain.textContent, "See the guide here.");
  assert.equal(said.querySelector("a"), null, "the shaped turn's link is text");
  assert.equal(said.textContent, "Read [Docs](https://x.org/)");
  assert.ok(said.querySelector("strong"), "with its marks kept");
  draft.unmountDraft();
  stream.remove();
});

test("the narrow screens' rules for the card are each written once", async () => {
  const { readFile } = await import("node:fs/promises");
  const css = await readFile(new URL("../src/view/draft.css", import.meta.url), "utf8");
  assert.equal(css.match(/\.obeya-draft \{ margin-left: 0;/g)?.length, 1);
});

test("a tick the annex took stays drawn when the chat read after it is lost, until a read brings it", async (t) => {
  if (!windowOr(t)) return;
  windowAt("/app/c/tsxdepcj9");
  let gets = 0;
  let lost = true;
  const ticked = { ...DRAFT, subs: SUBS.map((s, i) => ({ ...s, on: i !== 2 })) };
  const source = sourceBy((m, p) => {
    if (m === "GET" && p === "/chats/tsxdepcj9") {
      gets++;
      if (gets === 1) return { ok: true, status: 200, body: { chat: CHAT, lines: LINES, busy: false } };
      if (lost) return { ok: false, status: 0, body: null };
      return { ok: true, status: 200, body: { chat: { ...CHAT, version: 19 }, lines: [LINES[0], { ...LINES[1], draft: ticked }], busy: false } };
    }
    if (m === "PATCH") return { ok: true, status: 200, body: { draft: ticked, version: 19 } };
  });
  const { chat, toasts } = await mountBoth(source);
  const file = () => w.document.querySelector(".obeya-draft .obeya-btn.obeya-primary");
  await until(() => w.document.querySelector(".obeya-draft .obeya-subs input"));
  await tick(50);
  const box = w.document.querySelectorAll(".obeya-draft .obeya-subs input[type=checkbox]")[2];
  box.checked = false;
  box.dispatchEvent(new w.Event("change"));
  await until(() => gets >= 2);
  await tick(100);
  assert.deepEqual(source.asked.filter((x) => x.includes("/chats/")), ["GET /chats/tsxdepcj9", "PATCH /chats/tsxdepcj9/draft", "GET /chats/tsxdepcj9"]);
  assert.equal(file().textContent, "File 3 tickets", "the annex took the tick: the card keeps it though the read was lost");
  assert.equal(w.document.querySelectorAll(".obeya-draft .obeya-subs input[type=checkbox]")[2].checked, false);
  assert.deepEqual(toasts, []);
  lost = false;
  await chat.reloadChat();
  await tick(50);
  assert.equal(file().textContent, "File 3 tickets", "read again: drawn from the annex's draft");
  assert.ok(w.document.querySelector(".obeya-draft .obeya-subs > li:nth-child(3) .obeya-off"));
});

/** The draft with its third sub-ticket ticked off, titled `title`. */
const untickedDraft = (title = DRAFT.title) => ({ ...DRAFT, title, subs: SUBS.map((s, i) => ({ ...s, on: i !== 2 })) });

/**
 * A chat whose tick is held until `release()`; after it the chat reads as
 * `after(posted)` gives, and each File or Keep as draft is answered by
 * `press(tail, version)`. What was posted is kept as "tail version".
 */
function heldTick(after, press) {
  const posted = [];
  const held = { release: null, patched: false };
  const source = sourceBy(async (m, p, b) => {
    if (m === "GET" && p === "/chats/tsxdepcj9") {
      if (!held.patched) return { ok: true, status: 200, body: { chat: CHAT, lines: LINES, busy: false } };
      const { version, draft } = after(posted);
      return { ok: true, status: 200, body: { chat: { ...CHAT, version }, lines: [LINES[0], { ...LINES[1], draft }], busy: false } };
    }
    if (m === "PATCH") {
      await new Promise((r) => (held.release = r));
      held.patched = true;
      return { ok: true, status: 200, body: { draft: untickedDraft(), version: 19 } };
    }
    if (m === "POST" && p.startsWith("/chats/tsxdepcj9/draft/")) {
      const tail = p.slice(p.lastIndexOf("/") + 1);
      posted.push(tail + " " + b.version);
      return press(tail, b.version);
    }
    if (m === "GET" && p === "/state") return { ok: true, status: 200, body: { login: "alice", chats: [], commands: [], needs: [] } };
  });
  return { source, posted, held };
}

/** Unticks the third sub-ticket, then presses `label` while the tick is out. */
async function untickThenPress(held, label) {
  await until(() => w.document.querySelector(".obeya-draft .obeya-subs input"));
  await tick(50);
  const box = w.document.querySelectorAll(".obeya-draft .obeya-subs input[type=checkbox]")[2];
  box.checked = false;
  box.dispatchEvent(new w.Event("change"));
  await until(() => held.release);
  const btn = [...w.document.querySelectorAll(".obeya-draft .obeya-btn")].find((b) => b.textContent === label);
  btn.click();
  await tick(20);
  held.release();
}

test("File pressed while a tick is out never files a draft changed elsewhere meanwhile, and says so", async (t) => {
  if (!windowOr(t)) return;
  windowAt("/app/c/tsxdepcj9");
  const { source, posted, held } = heldTick(
    () => ({ version: 20, draft: untickedDraft("Something else entirely") }),
    () => ({ ok: true, status: 200, body: { number: 442, subs: [443, 444], version: 21 } }),
  );
  const { toasts } = await mountBoth(source);
  await untickThenPress(held, "File 3 tickets");
  await until(() => toasts.length);
  await tick(50);
  assert.deepEqual(posted, [], "a draft changed since the person saw it is never filed by this press");
  assert.deepEqual(toasts, ["This draft is not the one you saw. Look at it again."]);
  const file = w.document.querySelector(".obeya-draft .obeya-btn.obeya-primary");
  assert.equal(file.disabled, false, "the draft as it now stands is offered");
  assert.equal(w.document.querySelector(".obeya-draft-body h3").textContent, "Something else entirely");
});

test("Keep as draft pressed while a tick is out waits for it and is sent with the version it left", async (t) => {
  if (!windowOr(t)) return;
  windowAt("/app/c/tsxdepcj9");
  const { source, posted, held } = heldTick(
    () => ({ version: 19, draft: untickedDraft() }),
    () => ({ ok: true, status: 200, body: { version: 20 } }),
  );
  const { toasts } = await mountBoth(source);
  await untickThenPress(held, "Keep as draft");
  await until(() => posted.length);
  await tick(50);
  assert.deepEqual(posted, ["keep 19"]);
  assert.deepEqual(toasts, []);
});

test("a tick then File answered stale is sent again when the chat shows the very draft the person ticked", async (t) => {
  if (!windowOr(t)) return;
  windowAt("/app/c/tsxdepcj9");
  const { source, posted, held } = heldTick(
    (sent) => ({ version: sent.length ? 20 : 19, draft: untickedDraft() }),
    (tail, v) => (v === 19 ? { ok: false, status: 409, body: { error: "This chat changed in another window.", stale: true, version: 20 } } : { ok: true, status: 200, body: { number: 442, subs: [443, 444], version: 21 } }),
  );
  const { toasts } = await mountBoth(source);
  await untickThenPress(held, "File 3 tickets");
  await until(() => posted.length >= 2);
  await tick(50);
  assert.deepEqual(posted, ["file 19", "file 20"]);
  assert.deepEqual(toasts, []);
});

/** The chat and the draft mounted on `source` with no reread of the chat to offer. */
async function mountUnfollowed(source) {
  const chat = await chatMod();
  const draft = await draftMod();
  const toasts = [];
  const ctx = { document: w.document, store: { state: { login: "alice", phase: "ready", needs: [] }, actions: { patch: () => undefined } }, source, toast: (x) => toasts.push(x), confirm: async () => false };
  chat.mountChat(ctx);
  const was = console.error;
  console.error = () => undefined;
  try {
    await draft.mountDraftWith(ctx, async () => ({ ...chat, reloadChat: undefined }));
  } finally {
    console.error = was;
  }
  return toasts;
}

for (const [label, tail, said, answer] of [
  ["File 4 tickets", "file", "Filed", { number: 442, subs: [443, 444, 445], version: 22 }],
  ["Keep as draft", "keep", "Kept", { version: 20 }],
]) {
  test("without the chat's reread, a draft answered " + said.toLowerCase() + " says so on its press and offers nothing more", async (t) => {
    if (!windowOr(t)) return;
    windowAt("/app/c/tsxdepcj9");
    const source = sourceBy((m, p) => {
      if (m === "GET" && p === "/chats/tsxdepcj9") return { ok: true, status: 200, body: { chat: CHAT, lines: LINES, busy: false } };
      if (m === "POST" && p === "/chats/tsxdepcj9/draft/" + tail) return { ok: true, status: 200, body: answer };
    });
    const toasts = await mountUnfollowed(source);
    const btns = () => [...w.document.querySelectorAll(".obeya-draft .obeya-btn")];
    const btn = await until(() => btns().find((b) => b.textContent === label));
    await tick(50);
    btn.click();
    await until(() => btns().some((b) => b.textContent === said));
    await tick(50);
    const [file, , keep] = btns();
    assert.equal((tail === "file" ? file : keep).textContent, said);
    assert.equal(file.getAttribute("aria-busy"), null, "not said to be filing once answered");
    assert.equal(keep.getAttribute("aria-busy"), null);
    assert.deepEqual([file.disabled, keep.disabled], [true, true], "neither press is offered again");
    assert.ok([...w.document.querySelectorAll(".obeya-draft .obeya-subs input")].every((b) => b.disabled), "nor the ticks");
    file.click();
    keep.click();
    await tick(30);
    assert.equal(source.asked.filter((x) => x.startsWith("POST")).length, 1);
    assert.deepEqual(toasts, ["The draft card may not follow the chat."]);
  });
}

test("File pressed after a tick the annex took whose read was lost files the draft the person ticked once a read brings it", async (t) => {
  if (!windowOr(t)) return;
  windowAt("/app/c/tsxdepcj9");
  let gets = 0;
  let lost = true;
  const filed = [];
  const source = sourceBy((m, p, b) => {
    if (m === "GET" && p === "/chats/tsxdepcj9") {
      gets++;
      if (gets === 1) return { ok: true, status: 200, body: { chat: CHAT, lines: LINES, busy: false } };
      if (lost) return { ok: false, status: 0, body: null };
      return { ok: true, status: 200, body: { chat: { ...CHAT, version: 19 }, lines: [LINES[0], { ...LINES[1], draft: untickedDraft() }], busy: false } };
    }
    if (m === "PATCH") return { ok: true, status: 200, body: { version: 19 } };
    if (m === "POST" && p === "/chats/tsxdepcj9/draft/file") {
      filed.push(b.version);
      return { ok: true, status: 200, body: { number: 442, subs: [443, 444], version: 20 } };
    }
    if (m === "GET" && p === "/state") return { ok: true, status: 200, body: { login: "alice", chats: [], commands: [], needs: [] } };
  });
  const { toasts } = await mountBoth(source);
  const file = () => w.document.querySelector(".obeya-draft .obeya-btn.obeya-primary");
  await until(() => w.document.querySelector(".obeya-draft .obeya-subs input"));
  await tick(50);
  const box = w.document.querySelectorAll(".obeya-draft .obeya-subs input[type=checkbox]")[2];
  box.checked = false;
  box.dispatchEvent(new w.Event("change"));
  await until(() => gets >= 2);
  await tick(100);
  assert.equal(file().textContent, "File 3 tickets");
  file().click();
  await until(() => toasts.length);
  await tick(50);
  assert.deepEqual(filed, [], "nothing is filed on a draft the page could not read");
  assert.deepEqual(toasts, ["Cannot read the factory now."], "a read lost is said as that, not as a draft changed elsewhere");
  assert.equal(file().textContent, "File 3 tickets", "the ticks the annex took still show");
  assert.equal(file().disabled, false, "and File is offered again");
  lost = false;
  file().click();
  await until(() => filed.length);
  await tick(50);
  assert.deepEqual(filed, [19], "filed with the version that holds the draft the person ticked");
  assert.equal(toasts.length, 1);
});

/**
 * An annex that holds the draft and its version and takes a tick only at
 * its own version; the first read serves the chat, later ones as `read()`
 * says (null: lost), and each tick is answered lost while `patchLost()`.
 */
function modelAnnex(read, patchLost = () => false) {
  const annex = { draft: structuredClone(DRAFT), version: 18, patched: [], filed: [] };
  let gets = 0;
  const source = sourceBy((m, p, b) => {
    if (m === "GET" && p === "/chats/tsxdepcj9") {
      gets++;
      if (gets === 1) return { ok: true, status: 200, body: { chat: CHAT, lines: LINES, busy: false } };
      const r = read(annex);
      return r ? { ok: true, status: 200, body: r } : { ok: false, status: 0, body: null };
    }
    if (m === "PATCH") {
      annex.patched.push(b.version);
      if (patchLost()) return { ok: false, status: 0, body: null };
      if (b.version !== annex.version) return { ok: false, status: 409, body: { error: "This chat changed in another window.", stale: true, version: annex.version } };
      annex.draft = { ...annex.draft, split: b.split, subs: annex.draft.subs.map((s, i) => ({ ...s, on: b.subs[i] })) };
      annex.version++;
      return { ok: true, status: 200, body: { draft: annex.draft, version: annex.version } };
    }
    if (m === "POST" && p === "/chats/tsxdepcj9/draft/file") {
      annex.filed.push(b.version);
      if (b.version !== annex.version) return { ok: false, status: 409, body: { error: "This chat changed in another window.", stale: true, version: annex.version } };
      annex.version++;
      return { ok: true, status: 200, body: { number: 442, subs: [443, 444, 445], version: annex.version } };
    }
    if (m === "GET" && p === "/state") return { ok: true, status: 200, body: { login: "alice", chats: [], commands: [], needs: [] } };
  });
  return { source, annex };
}

const boxes = () => [...w.document.querySelectorAll(".obeya-draft .obeya-subs input[type=checkbox]")];
const filePress = () => w.document.querySelector(".obeya-draft .obeya-btn.obeya-primary");

/** Unticks sub-ticket `i` and waits for its answer and the read after it. */
async function untick(i, settled) {
  const box = boxes()[i];
  box.checked = false;
  box.dispatchEvent(new w.Event("change"));
  await until(settled);
  await tick(100);
}

test("a second tick after a read lost is sent with the version the annex named, and a refusal draws the ticks the annex took", async (t) => {
  if (!windowOr(t)) return;
  windowAt("/app/c/tsxdepcj9");
  let lostPatch = false;
  const { source, annex } = modelAnnex(() => null, () => lostPatch);
  const { toasts } = await mountBoth(source);
  await until(() => w.document.querySelector(".obeya-draft .obeya-subs input"));
  await tick(50);
  await untick(2, () => annex.version === 19 && source.asked.length >= 3);
  assert.equal(filePress().textContent, "File 3 tickets");
  lostPatch = true;
  await untick(1, () => toasts.length);
  assert.deepEqual(toasts, ["Cannot read the factory now."]);
  assert.equal(filePress().textContent, "File 3 tickets", "the annex holds the first tick: the card draws it, not the line read before it");
  assert.deepEqual(boxes().map((b) => b.checked), [true, true, false]);
  lostPatch = false;
  await untick(1, () => annex.version === 20);
  assert.deepEqual(annex.patched, [18, 19, 19], "each tick is sent with the version the last answer left");
  assert.equal(filePress().textContent, "File 2 tickets");
});

test("a tick the annex took whose read was lost is dropped once a read past it shows the annex's draft", async (t) => {
  if (!windowOr(t)) return;
  windowAt("/app/c/tsxdepcj9");
  let lost = true;
  // Another window ticks the third sub-ticket back on: v20 holds the draft as it was.
  const { source, annex } = modelAnnex((a) => (lost ? null : { chat: { ...CHAT, version: 20 }, lines: LINES, busy: false }));
  const { chat, toasts } = await mountBoth(source);
  await until(() => w.document.querySelector(".obeya-draft .obeya-subs input"));
  await tick(50);
  await untick(2, () => annex.version === 19 && source.asked.length >= 3);
  assert.equal(filePress().textContent, "File 3 tickets");
  lost = false;
  annex.version = 20;
  annex.draft = structuredClone(DRAFT);
  await chat.reloadChat();
  await tick(50);
  assert.equal(filePress().textContent, "File 4 tickets", "the card draws the annex's draft at v20");
  assert.equal(boxes()[2].checked, true);
  filePress().click();
  await until(() => annex.filed.length);
  await tick(50);
  assert.deepEqual(annex.filed, [20], "File files the draft the annex holds");
  assert.deepEqual(toasts, []);
});

test("a filing answered whose read after it is lost says it was filed and is not offered again", async (t) => {
  if (!windowOr(t)) return;
  windowAt("/app/c/tsxdepcj9");
  const { source, annex } = modelAnnex(() => null);
  const { toasts } = await mountBoth(source);
  await until(() => filePress());
  await tick(50);
  filePress().click();
  await until(() => annex.filed.length && source.asked.filter((x) => x === "GET /chats/tsxdepcj9").length >= 2);
  await tick(100);
  assert.equal(filePress().textContent, "Filed");
  assert.equal(filePress().disabled, true, "filed: not offered again");
  filePress().click();
  await tick(50);
  assert.deepEqual(annex.filed, [18], "a second press sends nothing");
  assert.deepEqual(toasts, []);
});
