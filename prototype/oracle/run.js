// The oracle: the prototype's behaviour, as named scenarios with checks.
//
// Each scenario loads ../index.html afresh in jsdom, acts as a person would
// (clicks, types, waits for the helper) and checks what the page shows. The
// built Obeya's end-to-end tests replay the same scenarios against its own
// pages; where the two disagree, the prototype is the reference unless a
// decision in docs/decisions.md changes it first.
//
// Run: npm install && npm test (from this folder). Exits 1 on any failure.

const fs = require("fs");
const path = require("path");
const { JSDOM, VirtualConsole } = require("jsdom");

const PAGE = fs.readFileSync(path.join(__dirname, "..", "index.html"), "utf8");
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

// One fresh page. The browser features jsdom lacks are stood in for:
// <dialog>, matchMedia, scrolling, the Web Animations API, and copying,
// which records what was copied.
function load() {
  const errors = [];
  const vc = new VirtualConsole();
  vc.on("jsdomError", (e) => errors.push(e.message));
  const copied = [];
  const dom = new JSDOM(PAGE, {
    runScripts: "dangerously",
    pretendToBeVisual: true,
    url: "http://192.168.42.155:8765/",
    virtualConsole: vc,
    beforeParse(w) {
      w.HTMLDialogElement.prototype.showModal = function () { this.open = true; };
      w.HTMLDialogElement.prototype.close = function () { this.open = false; this.dispatchEvent(new w.Event("close")); };
      w.matchMedia = () => ({ matches: false, addEventListener() {} });
      w.Element.prototype.scrollIntoView = function () {};
      w.Element.prototype.animate = function () { const a = { onfinish: null }; setTimeout(() => a.onfinish && a.onfinish(), 10); return a; };
      w.document.execCommand = (cmd) => {
        const f = w.document.querySelector("textarea[readonly]");
        if (cmd === "copy" && f) copied.push(f.value);
        return cmd === "copy";
      };
    },
  });
  const w = dom.window, d = w.document;
  const all = (sel) => [...d.querySelectorAll(sel)];
  const byText = (sel, text) => all(sel).find((e) => e.textContent.includes(text));
  const say = (text) => {
    d.getElementById("box").value = text;
    d.getElementById("compose").dispatchEvent(new w.Event("submit", { cancelable: true }));
  };
  const type = (text) => {
    const b = d.getElementById("box");
    b.value = text; b.setSelectionRange(text.length, text.length);
    b.dispatchEvent(new w.Event("input"));
  };
  const search = async (word) => {
    const q = d.getElementById("q");
    q.value = word; q.dispatchEvent(new w.Event("input"));
    await wait(450);
    return all("#results .hit");
  };
  return { w, d, all, byText, say, type, search, errors, copied, close: () => w.close() };
}

const scenarios = [];
const scenario = (name, fn) => scenarios.push({ name, fn });

// ---- The page ----

scenario("the brand and the greeting", async (p, check) => {
  await wait(100);
  check("page title", p.d.title === "Tehas obeya");
  check("logo, logotype and the OBEYA tag", !!p.d.querySelector(".mark .logo") && !!p.d.querySelector(".mark .wordmark") && p.d.querySelector(".mark small").textContent === "Obeya");
  check("greets the person by login", /, @alice\.$/.test(p.d.querySelector(".hello h1").textContent));
  check("the foot names the release", /^tehas industry v\d+\.\d+\.\d+$/.test(p.d.querySelector("body > .foot").textContent));
  check("needs you lists three things", p.all("#attn .row").length >= 3);
});

// ---- The wizard ----

scenario("the wizard splits an idea and files it", async (p, check) => {
  await wait(100);
  p.byText(".start", "Start a new ticket").click(); await wait(1300);
  check("asks idea or problem", !!p.byText(".say.bot .msg", "Is this an idea"));
  p.byText(".choice", "An idea").click(); await wait(1400);
  p.say("A search box for finding tickets"); await wait(1200);
  p.byText(".choice", "No, something new").click(); await wait(1500);
  check("draft split into sub-tickets", p.all(".draft .subs li").length === 3);
  const file = p.byText(".draft .btn.primary", "File");
  check("file button counts the tickets, names no tracker", file && file.textContent === "File 4 tickets");
  file.click();
  check("filing shows it is busy", file.getAttribute("aria-busy") === "true");
  await wait(2600);
  check("filed with its sub-tickets", !!p.byText(".note", "and 3 sub-tickets"));
  check("says it joins the backlog", !!p.byText(".say.bot .msg", "backlog"));
});

// ---- The assistant and the ticket view ----

scenario("a ticket's chat, its view and a press", async (p, check) => {
  await wait(100);
  p.byText("#attn .row", "#431").click(); await wait(1000);
  check("progress line in the chat", !!p.d.querySelector("#progress .progress-in.compact"));
  p.d.querySelector(".topic-open").click(); await wait(600);
  check("the ticket view has text, actions and comments", !!p.byText("#sheet .sheet-sec h3", "Ticket") && !!p.byText("#sheet .sheet-sec h3", "Actions") && !!p.byText("#sheet .sheet-sec h3", "Comments"));
  p.byText("#sheet .btn", "Try again").click(); await wait(1000);
  check("the press closes the view", !p.d.getElementById("sheet").open);
  check("the thread notes the press", !!p.byText(".note", "pressed try again on #431"));
  await wait(2000);
  check("the status change is said in the thread", !!p.byText(".say.bot .change", "Production"));
  check("frozen while built", !!p.d.querySelector("#progress .frozen"));
});

scenario("comments on a frozen ticket wait for the work", async (p, check) => {
  await wait(100);
  p.d.getElementById("tasks-btn").click(); await wait(500);
  p.byText("#mega .mega-row", "#440").click(); await wait(1000);
  p.say("Please keep the footer small"); await wait(100);
  check("kept for later", !!p.d.querySelector(".msg.me.queued"));
  check("no answer yet", !p.byText(".say.bot .msg", "Comments left while it was frozen"));
  await wait(36000); // the sample news moves #440 on
  check("answered when the work is done", !!p.byText(".say.bot .msg", "Comments left while it was frozen"));
});

// ---- Releases ----

scenario("the board: auto release and epics as one", async (p, check) => {
  await wait(100);
  check("milestones shows the live release", /Live 0\.8/.test(p.d.getElementById("milestones").textContent));
  p.d.getElementById("milestones").click(); await wait(500);
  p.byText("#mega .btn", "Open the Milestones view").click(); await wait(1000);
  check("three columns: current, next, backlog", p.all("#sheet .board-col").length === 3 && !!p.byText("#sheet .ms-when", "backlog"));
  check("epics framed as one", p.all("#sheet .board-group").length > 0);
  p.d.querySelector("#sheet .btn.auto").click(); await wait(1100);
  check("a plan is proposed, nothing saved", !!p.byText("#sheet .plan-banner", "Nothing is saved until you apply"));
  const open = p.all("#sheet .board-col").slice(0, 2).map((c) => c.querySelectorAll(".board-card:not(.done)").length);
  check("current and next take at most ten", open.every((n) => n <= 10));
  p.byText("#sheet .btn", "Apply plan").click(); await wait(1200);
  check("applied and saved", !!p.byText("#board-save", "saved") || !!p.byText("#board-save", "Saving"));
  check("ready to merge shows almost done", !!p.d.querySelector("#sheet .board-card.almost, #sheet .board-card.done"));
});

// ---- Chats ----

scenario("a chat that needs a decision keeps running in the background", async (p, check) => {
  await wait(100);
  p.byText(".start", "Start a new ticket").click(); await wait(1300);
  p.byText(".choice", "An idea").click(); await wait(1400);
  p.say("Export the board to a spreadsheet"); await wait(50);
  check("its row shows it is working", !!p.d.querySelector("#chats .row .spin"));
  p.all("#chats .row")[1].click(); await wait(1500);
  const bell = p.byText("#attn .row.remind", "A decision is waiting");
  check("the reminder shakes under needs you", !!bell && bell.classList.contains("nudge"));
  bell.click(); await wait(100);
  check("opening it shows the choice and clears the reminder", !!p.d.querySelector(".choices:not(.offer) button:not(:disabled)") && !p.byText("#attn .row.remind", "A decision"));
});

scenario("a message in the wrong chat is pointed to the right one", async (p, check) => {
  await wait(100);
  p.say("Can the dark theme charts use softer colours?"); await wait(1200);
  check("points to the dark mode chat", !!p.byText(".say.bot .msg", "sounds like what you discussed"));
  p.byText(".choice", "Continue there").click(); await wait(1500);
  check("continued there", /Dark mode/.test(p.d.querySelector("#topic b").textContent) && !!p.byText(".msg.me", "softer colours"));
  p.say("How is the weather"); await wait(1200);
  check("no pointing without a fit", !/sounds like/.test(p.all(".say.bot .msg").pop().textContent));
});

scenario("mentions, commands and privacy", async (p, check) => {
  await wait(100);
  p.type("/ch");
  check("slash autocompletes a shared command with its source", !!p.byText(".ac-row", "/check") && !!p.byText(".ac-row", "from @bobby"));
  p.type("see #j1");
  check("another person's chat is never suggested", !p.byText(".ac-row", "#j1i2j3123"));
  p.say("Compare with #j1i2j3123 and #432"); await wait(1300);
  check("another person's chat is not shared", !!p.byText(".say.bot .msg", "Chats are one-to-one"));
  check("offers to take a related ticket to its chat", !!p.byText(".choice", "Start a chat about #432"));
  p.say("/define weekly: Summarise the week"); await wait(1200);
  p.say("/commands"); await wait(300);
  check("a defined command is listed", !!p.byText(".cmd-row", "/weekly"));
});

scenario("markdown, links and copying", async (p, check) => {
  await wait(100);
  p.say("**Bold** with `code`, see #427\n\n```\nlet x = 1;\n```\n<script>alert(1)</script>"); await wait(50);
  const m = p.all(".msg.me").pop();
  check("markdown is formatted", !!m.querySelector("b") && !!m.querySelector("p code") && !!m.querySelector("pre"));
  check("markup is escaped, not run", !m.querySelector("script") && m.textContent.includes("<script>"));
  check("a ticket number is a link", !!m.querySelector(".ref-chip.ticket"));
  m.querySelector(".code-copy").click(); await wait(20);
  check("a code block copies its code", p.copied.pop() === "let x = 1;");
  p.byText(".start", "What needs me") && p.byText(".start", "What needs me").click();
  p.d.querySelector(".chat-who").click(); await wait(20);
  check("copying a chat gives Name#id", /^[A-ZÄÖ][a-zäö]+#[a-z0-9]{9}$/.test(p.copied.pop() || ""));
});

scenario("search: tickets and one's own chats, by meaning too", async (p, check) => {
  await wait(100);
  const hits = await p.search("slow");
  check("finds by meaning, marked related", hits.some((h) => /Faster first load/.test(h.textContent) && /related/.test(h.textContent)));
  check("no false match inside a word", !hits.some((h) => /reload/.test(h.textContent)));
});

scenario("removing and clearing reach the search too", async (p, check) => {
  await wait(100);
  p.byText("#chats .row", "Dark mode").click(); await wait(300);
  check("found before", (await p.search("track")).length > 0);
  p.byText(".act", "Remove chat").click(); await wait(50);
  check("the question says it is not in a logbook", !!p.byText("#confirm p", "not part of"));
  p.d.querySelector("#confirm .btn.danger").click(); await wait(800);
  check("gone from search after", (await p.search("track")).length === 0);
  p.d.getElementById("user").click();
  p.byText(".up-item", "Clear my history").click();
  p.d.querySelector("#confirm .btn.danger").click(); await wait(1500);
  check("history cleared", p.all("#chats .row").length <= 1);
});

(async () => {
  let failed = 0;
  for (const s of scenarios) {
    const p = load();
    const fails = [];
    const check = (what, ok) => { if (!ok) fails.push(what); };
    try { await s.fn(p, check); } catch (e) { fails.push("threw: " + e.message); }
    for (const e of p.errors) fails.push("page error: " + e);
    p.close();
    failed += fails.length ? 1 : 0;
    console.log((fails.length ? "FAIL " : "ok   ") + s.name + (fails.length ? "\n       " + fails.join("\n       ") : ""));
  }
  console.log(failed ? "\n" + failed + " of " + scenarios.length + " scenarios failed" : "\nall " + scenarios.length + " scenarios pass");
  process.exit(failed ? 1 : 0);
})();
