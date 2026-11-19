// The oracle's scenarios: the prototype's behaviour, named, with checks.
//
// Each scenario acts as a person would (clicks, types, waits for the helper)
// and checks what the page shows, only through `p`, the page a driver gives:
//
//   p.d, p.w            the document and window in view
//   p.all(sel)          every element matching
//   p.byText(sel, text) the first matching element whose text includes text
//   p.say(text)         send a message from the box
//   p.type(text)        type into the box, as for autocomplete
//   p.search(word)      search, wait for the results, return the hits
//   p.copied            what was copied, last last
//   p.wait(ms)          wait
//   p.route()           the view's address, as the built page has it under
//                       its base: "/t/431?view=ticket"
//   p.goto(route)       open a fresh page at an address
//   p.reload()          reload the page at its address
//   p.back(), p.forward() the browser's buttons
//
// driver-prototype.js runs them on ../index.html; the built Obeya runs the
// same scenarios against its own pages. Where the two disagree, the
// prototype is the reference unless a decision in docs/decisions.md changes
// it first.

/** @type {{ name: string, run: (p: any, check: (what: string, ok: boolean) => void) => Promise<void> }[]} */
export const scenarios = [];
const scenario = (name, run) => scenarios.push({ name, run });


// ---- The page ----

scenario("the brand and the greeting", async (p, check) => {
  await p.wait(100);
  check("page title", p.d.title === "Tehas obeya");
  check("logo, logotype and the OBEYA tag", !!p.d.querySelector(".mark .obeya-logo") && !!p.d.querySelector(".mark .obeya-wordmark") && p.d.querySelector(".mark small").textContent === "Obeya");
  check("greets the person by login", /, @alice\.$/.test(p.d.querySelector(".obeya-hello h1").textContent));
  check("the foot names the release", /^tehas industry v\d+\.\d+\.\d+$/.test(p.d.querySelector("body > .foot").textContent));
  check("needs you lists three things", p.all("#obeya-attn .obeya-row").length >= 3);
});

// ---- The wizard ----

scenario("the wizard splits an idea and files it", async (p, check) => {
  await p.wait(100);
  p.byText(".obeya-start", "Start a new ticket").click(); await p.wait(1300);
  check("asks idea or problem", !!p.byText(".obeya-say.obeya-bot .obeya-msg", "Is this an idea"));
  p.byText(".obeya-choice", "An idea").click(); await p.wait(1400);
  p.say("A search box for finding tickets"); await p.wait(1200);
  p.byText(".obeya-choice", "No, something new").click(); await p.wait(1500);
  check("draft split into sub-tickets", p.all(".obeya-draft .obeya-subs li").length === 3);
  const file = p.byText(".obeya-draft .obeya-btn.obeya-primary", "File");
  check("file button counts the tickets, names no tracker", file && file.textContent === "File 4 tickets");
  file.click();
  check("filing shows it is busy", file.getAttribute("aria-busy") === "true");
  await p.wait(2600);
  const filed = p.byText(".obeya-note", "and 3 sub-tickets");
  check("filed with its sub-tickets", !!filed);
  check("new numbers are free ones", !!filed && !/#(44[3-9]|45[0-7])\b/.test(filed.textContent));
  check("says it joins the backlog", !!p.byText(".obeya-say.obeya-bot .obeya-msg", "backlog"));
});

scenario("filing into an epic counts only what is filed", async (p, check) => {
  await p.wait(100);
  p.byText("#obeya-chats .obeya-row", "Search box for tickets").click(); await p.wait(200);
  p.byText(".obeya-choice", "Yes, add it to #430").click(); await p.wait(1500);
  check("draft split into sub-tickets", p.all(".obeya-draft .obeya-subs li").length === 3);
  const file = () => p.byText(".obeya-draft .obeya-btn.obeya-primary", "File");
  check("joining an epic files no parent, so the press counts the sub-tickets", file() && file().textContent === "File 3 tickets");
  const box = (i) => p.all(".obeya-draft .obeya-subs input[type=checkbox]")[i];
  box(2).click(); await p.wait(50);
  check("unticking one counts one less", file() && file().textContent === "File 2 tickets");
  box(1).click(); await p.wait(50);
  check("one sub-ticket is one ticket", file() && file().textContent === "File the ticket");
  box(1).click(); await p.wait(50);
  file().click(); await p.wait(2600);
  const filed = p.byText(".obeya-note", "filed 2 sub-tickets of epic #430");
  check("files the sub-tickets into the epic, with no parent", !!filed && (filed.textContent.match(/#\d+/g) || []).length === 3);
  check("names the sub-tickets it filed", !!p.byText(".obeya-say.obeya-bot .obeya-md", "Filed as #") && / and #\d+\. They are taken in order/.test(p.byText(".obeya-say.obeya-bot .obeya-md", "Filed as #").textContent));
  check("says they are part of the epic", !!p.byText(".obeya-say.obeya-bot .obeya-msg", "part of epic"));
  check("the chat is now about the epic", !!p.byText("#obeya-topic .obeya-view", "View epic"));
});

// ---- The assistant and the ticket view ----

scenario("a ticket's chat, its view and a press", async (p, check) => {
  await p.wait(100);
  p.byText("#obeya-attn .obeya-row", "#431").click(); await p.wait(1000);
  check("progress line in the chat", !!p.d.querySelector("#obeya-progress .obeya-progress-in.obeya-compact"));
  p.d.querySelector(".obeya-topic-open").click(); await p.wait(600);
  check("the ticket view has text, actions and comments", !!p.byText("#obeya-sheet .obeya-sheet-sec h3", "Ticket") && !!p.byText("#obeya-sheet .obeya-sheet-sec h3", "Actions") && !!p.byText("#obeya-sheet .obeya-sheet-sec h3", "Comments"));
  p.byText("#obeya-sheet .obeya-btn", "Try again").click(); await p.wait(1000);
  check("the press closes the view", !p.d.getElementById("obeya-sheet").open);
  check("the thread notes the press", !!p.byText(".obeya-note", "pressed try again on #431"));
  await p.wait(2000);
  check("the status change is said in the thread", !!p.byText(".obeya-say.obeya-bot .obeya-change", "Production"));
  check("frozen while built", !!p.d.querySelector("#obeya-progress .obeya-frozen"));
});

// One wait for the sample news serves both: it moves #427 to ready to merge
// with no preview, and #440, whose preview is up.
scenario("the news: comments wait for the work, and a ticket ready to merge says to try it", async (p, check) => {
  await p.wait(100);
  p.d.getElementById("obeya-tasks-btn").click(); await p.wait(500);
  p.byText("#obeya-mega .obeya-mega-row", "#440").click(); await p.wait(1000);
  p.say("Please keep the footer small"); await p.wait(100);
  check("kept for later", !!p.d.querySelector(".obeya-msg.obeya-me.obeya-queued"));
  check("no answer yet", !p.byText(".obeya-say.obeya-bot .obeya-msg", "Comments left while it was frozen"));
  p.d.getElementById("obeya-newchat").click(); await p.wait(100);
  await p.wait(36000); // the sample news moves #440 on
  const row = (title) => p.byText("#obeya-chats .obeya-row", title);
  check("the chat about a ticket ready to merge comes to the top", p.all("#obeya-chats .obeya-row")[0] === row("Footer overlaps the chat on phones"));
  check("both chats are marked unread", !!row("Footer overlaps")?.classList.contains("obeya-unread") && !!row("Wizard keeps answers")?.classList.contains("obeya-unread"));
  row("Footer overlaps").click(); await p.wait(100);
  check("answered when the work is done", !!p.byText(".obeya-say.obeya-bot .obeya-msg", "Comments left while it was frozen"));
  const ready = p.byText(".obeya-say.obeya-bot .obeya-msg p", "is ready to merge");
  const link = ready && ready.querySelector("a.obeya-try");
  check("with its preview up, the line says to try it", !!ready && ready.textContent === "#440 is ready to merge. Try it: uat-470.acme.tehas");
  check("the link is the preview, named by its host", !!link && link.getAttribute("href") === "https://uat-470.acme.tehas/" && link.textContent === "uat-470.acme.tehas");
  p.d.querySelector(".obeya-topic-open").click(); await p.wait(600);
  const tryIt = p.d.querySelector("#obeya-sheet a.obeya-try");
  const pr = p.byText("#obeya-sheet a.obeya-btn", "Open the pull request");
  check("the ticket view offers Try it beside the pull request", !!tryIt && !!pr && tryIt.textContent === "Try it" && tryIt.getAttribute("href") === "https://uat-470.acme.tehas/" && tryIt.parentElement === pr.parentElement);
  p.d.querySelector("#obeya-sheet .obeya-close").click(); await p.wait(50);
  row("Wizard keeps answers").click(); await p.wait(100);
  const bare = p.byText(".obeya-say.obeya-bot .obeya-msg p", "is ready to merge");
  check("with no preview, the line has no link", !!bare && bare.textContent === "#427 is ready to merge." && !bare.querySelector("a"));
  p.d.querySelector(".obeya-topic-open").click(); await p.wait(600);
  check("and its ticket view has no Try it", !!p.byText("#obeya-sheet a.obeya-btn", "Open the pull request") && !p.d.querySelector("#obeya-sheet a.obeya-try"));
  const said = p.d.getElementById("obeya-stream").textContent + (ready ? ready.textContent : "");
  check("no word of UAT or preview", !/\bUAT\b/.test(said) && !/preview/i.test(said));
});

// ---- Releases ----

scenario("the board: auto release and epics as one", async (p, check) => {
  await p.wait(100);
  check("milestones shows the live release", /Live 0\.8/.test(p.d.getElementById("obeya-milestones").textContent));
  p.d.getElementById("obeya-milestones").click(); await p.wait(500);
  p.byText("#obeya-mega .obeya-btn", "Open the Milestones view").click(); await p.wait(1000);
  check("three columns: current, next, backlog", p.all("#obeya-sheet .obeya-board-col").length === 3 && !!p.byText("#obeya-sheet .obeya-ms-when", "backlog"));
  check("epics framed as one", p.all("#obeya-sheet .obeya-board-group").length > 0);
  p.d.querySelector("#obeya-sheet .obeya-btn.obeya-auto").click(); await p.wait(1100);
  check("a plan is proposed, nothing saved", !!p.byText("#obeya-sheet .obeya-plan-banner", "Nothing is saved until you apply"));
  const open = p.all("#obeya-sheet .obeya-board-col").slice(0, 2).map((c) => c.querySelectorAll(".obeya-board-card:not(.obeya-done)").length);
  check("current and next take at most ten", open.every((n) => n <= 10));
  p.byText("#obeya-sheet .obeya-btn", "Apply plan").click(); await p.wait(1200);
  check("applied and saved", !!p.byText("#obeya-board-save", "saved") || !!p.byText("#obeya-board-save", "Saving"));
  check("ready to merge shows almost done", !!p.d.querySelector("#obeya-sheet .obeya-board-card.obeya-almost, #obeya-sheet .obeya-board-card.obeya-done"));
});

// ---- Chats ----

scenario("a chat that needs a decision keeps running in the background", async (p, check) => {
  await p.wait(100);
  p.byText(".obeya-start", "Start a new ticket").click(); await p.wait(1300);
  p.byText(".obeya-choice", "An idea").click(); await p.wait(1400);
  p.say("Export the board to a spreadsheet"); await p.wait(50);
  check("its row shows it is working", !!p.d.querySelector("#obeya-chats .obeya-row .obeya-spin"));
  p.all("#obeya-chats .obeya-row")[1].click(); await p.wait(1500);
  const bell = p.byText("#obeya-attn .obeya-row.obeya-remind", "A decision is waiting");
  check("the reminder shakes under needs you", !!bell && bell.classList.contains("obeya-nudge"));
  bell.click(); await p.wait(100);
  check("opening it shows the choice and clears the reminder", !!p.d.querySelector(".obeya-choices:not(.obeya-offer) button:not(:disabled)") && !p.byText("#obeya-attn .obeya-row.obeya-remind", "A decision"));
});

scenario("a message in the wrong chat is pointed to the right one", async (p, check) => {
  await p.wait(100);
  p.say("Can the dark theme charts use softer colours?"); await p.wait(1200);
  check("points to the dark mode chat", !!p.byText(".obeya-say.obeya-bot .obeya-msg", "sounds like what you discussed"));
  p.byText(".obeya-choice", "Continue there").click(); await p.wait(1500);
  check("continued there", /Dark mode/.test(p.d.querySelector("#obeya-topic b").textContent) && !!p.byText(".obeya-msg.obeya-me", "softer colours"));
  p.say("How is the weather"); await p.wait(1200);
  check("no pointing without a fit", !/sounds like/.test(p.all(".obeya-say.obeya-bot .obeya-msg").pop().textContent));
});

scenario("mentions, commands and privacy", async (p, check) => {
  await p.wait(100);
  p.type("/ch");
  check("slash autocompletes a shared command with its source", !!p.byText(".obeya-ac-row", "/check") && !!p.byText(".obeya-ac-row", "from @bobby"));
  p.type("see #j1");
  check("another person's chat is never suggested", !p.byText(".obeya-ac-row", "#j1i2j3123"));
  p.say("Compare with #j1i2j3123 and #432"); await p.wait(1300);
  const notShared = p.byText(".obeya-say.obeya-bot .obeya-md", "Chats are one-to-one");
  check("another person's chat is not shared", !!notShared && notShared.textContent.trim() === "Chats are one-to-one, so that chat is not shared here.");
  check("never says whose chat it is", !!notShared && !/bobby/.test(notShared.textContent));
  p.say("Compare with #zz9zz9zz9"); await p.wait(1300);
  const none = p.all(".obeya-say.obeya-bot .obeya-md").find((m) => m !== notShared && /one-to-one/.test(m.textContent));
  check("a chat that is not there reads the same, so it never says whether one exists", !!none && none.textContent.trim() === notShared.textContent.trim());
  check("offers to take a related ticket to its chat", !!p.byText(".obeya-choice", "Start a chat about #432"));
  p.say("/define weekly: Summarise the week"); await p.wait(1200);
  p.say("/commands"); await p.wait(300);
  check("a defined command is listed", !!p.byText(".obeya-cmd-row", "/weekly"));
});

scenario("markdown, links and copying", async (p, check) => {
  await p.wait(100);
  p.say("**Bold** with `code`, see #427\n\n```\nlet x = 1;\n```\n<script>alert(1)</script>"); await p.wait(50);
  const m = p.all(".obeya-msg.obeya-me").pop();
  check("markdown is formatted", !!m.querySelector("strong") && !m.querySelector("b") && !!m.querySelector("p code") && !!m.querySelector("pre"));
  check("markup is escaped, not run", !m.querySelector("script") && m.textContent.includes("<script>"));
  const chip = m.querySelector("a.obeya-ref-chip.obeya-ticket");
  check("a ticket number is a link to its address", !!chip && chip.getAttribute("href").endsWith("/t/427"));
  m.querySelector(".obeya-code-copy").click(); await p.wait(20);
  check("a code block copies its code", p.copied.pop() === "let x = 1;");
  p.byText(".obeya-start", "What needs me") && p.byText(".obeya-start", "What needs me").click();
  p.d.querySelector(".obeya-chat-who").click(); await p.wait(20);
  check("copying a chat gives Name#id, the id with a letter", /^[A-ZÄÖ][a-zäö]+#(?=[0-9]*[a-z])[a-z0-9]{9}$/.test(p.copied.pop() || ""));
  p.say("Keep `**this**` as it is, and *this* too"); await p.wait(50);
  const k = p.all(".obeya-msg.obeya-me").pop();
  check("nothing is formatted inside inline code", !!k.querySelector("code") && k.querySelector("code").textContent === "**this**" && !k.querySelector("code strong") && !!k.querySelector("em"));
});

scenario("search: tickets and one's own chats, by meaning too", async (p, check) => {
  await p.wait(100);
  const hits = await p.search("slow");
  check("finds by meaning, marked related", hits.some((h) => /Faster first load/.test(h.textContent) && /related/.test(h.textContent)));
  check("no false match inside a word", !hits.some((h) => /reload/.test(h.textContent)));
  const both = await p.search("dark"), heads = p.all("#obeya-results .obeya-res-head").map((h) => h.textContent);
  check("one's own chats list above the tickets", heads.length === 2 && /^In your chats/.test(heads[0]) && /^Tickets/.test(heads[1])
    && both.length > 1 && !both[0].querySelector(".obeya-num") && !!both[both.length - 1].querySelector(".obeya-num"));
});

scenario("removing and clearing reach the search too", async (p, check) => {
  await p.wait(100);
  p.byText("#obeya-chats .obeya-row", "Dark mode").click(); await p.wait(300);
  check("found before", (await p.search("track")).length > 0);
  p.byText(".obeya-act", "Remove chat").click(); await p.wait(50);
  check("the question says it is not in a logbook", !!p.byText("#obeya-confirm p", "not part of"));
  p.d.querySelector("#obeya-confirm .obeya-btn.obeya-danger").click(); await p.wait(800);
  check("gone from search after", (await p.search("track")).length === 0);
  p.d.getElementById("obeya-user").click();
  p.byText(".obeya-up-item", "Clear my history").click();
  p.d.querySelector("#obeya-confirm .obeya-btn.obeya-danger").click(); await p.wait(1500);
  check("history cleared", p.all("#obeya-chats .obeya-row").length <= 1);
});

// ---- Addresses ----
// The address always names the view on screen: a copied link, a reload or
// the back button lands on the same view.

scenario("every view has an address", async (p, check) => {
  await p.wait(100);
  check("a new chat is the base", p.route() === "/");
  p.byText("#obeya-attn .obeya-row", "#431").click(); await p.wait(1000);
  check("a ticket's chat is named by the ticket", p.route() === "/t/431");
  p.d.querySelector(".obeya-topic-open").click(); await p.wait(600);
  check("the ticket view over it", p.route() === "/t/431?view=ticket");
  p.d.querySelector("#obeya-sheet .obeya-close").click(); await p.wait(50);
  check("closing the view takes it out", p.route() === "/t/431");
  p.d.getElementById("obeya-milestones").click(); await p.wait(500);
  check("a mega menu has no address", p.route() === "/t/431");
  p.byText("#obeya-mega .obeya-btn", "Open the Milestones view").click(); await p.wait(1000);
  check("the board", p.route() === "/t/431?view=milestones");
  p.d.querySelector("#obeya-sheet .obeya-btn.obeya-auto").click(); await p.wait(1100);
  check("a proposed plan", p.route() === "/t/431?view=milestones&plan=auto");
  p.d.querySelector("#obeya-sheet .obeya-close").click(); await p.wait(50);
  p.say("/commands"); await p.wait(300);
  check("the commands", p.route() === "/t/431?view=commands");
  p.d.querySelector("#obeya-sheet .obeya-close").click(); await p.wait(50);
  p.d.getElementById("obeya-tasks-btn").click(); await p.wait(500);
  p.byText("#obeya-mega .obeya-btn", "View all tasks").click(); await p.wait(500);
  check("a list, with its order", p.route() === "/t/431?list=tasks&sort=stage&dir=asc");
  p.byText("#obeya-list-body th button", "Ticket").click(); await p.wait(50);
  const f = p.d.getElementById("obeya-list-filter");
  f.value = "wizard"; f.dispatchEvent(new p.w.Event("input")); await p.wait(50);
  check("sorting and filtering are in it", p.route() === "/t/431?list=tasks&sort=title&dir=asc&filter=wizard");
  p.d.getElementById("obeya-list-close").click(); await p.wait(50);
  const hits = await p.search("track");
  check("search words", p.route() === "/t/431?q=track");
  const hit = hits.find((h) => /Dark mode/.test(h.textContent));
  hit.click(); await p.wait(100);
  check("a line a search hit opened", /^\/t\/421#m-\d+$/.test(p.route()) && !!p.d.querySelector(".obeya-found"));
  p.byText("#obeya-chats .obeya-row", "Search box for tickets").click(); await p.wait(100);
  check("a chat of one's own, by its id", p.route() === "/c/sb9x4tk3q");
  await p.search("slow");
  check("search words again", p.route() === "/c/sb9x4tk3q?q=slow");
  p.d.getElementById("obeya-stream").click(); await p.wait(50);
  check("folded results take the words out", p.route() === "/c/sb9x4tk3q");
  p.d.getElementById("obeya-newchat").click(); await p.wait(100);
  check("a new chat is the base again", p.route() === "/");
  p.say("Where do the release notes go?"); await p.wait(100);
  check("a new chat is named by its id once it has words", /^\/c\/(?=[2-9]*[a-z])[abcdefghjkmnpqrstuvwxyz23456789]{9}$/.test(p.route()));
  p.d.getElementById("obeya-tasks-btn").click(); await p.wait(500);
  p.byText("#obeya-mega .obeya-btn", "Anchor").click(); await p.wait(50);
  const kept = (s) => { try { return Object.keys(s); } catch (_) { return []; } };
  check("nothing of a view is kept in the browser", [...kept(p.w.localStorage), ...kept(p.w.sessionStorage)].every((k) => /draft/i.test(k)));
});

scenario("a reload lands on the same view", async (p, check) => {
  await p.wait(100);
  const at = async (route, ms = 800) => { p.goto(route); await p.wait(ms); return p.route(); };
  check("a ticket's view", await at("/t/431?view=ticket") === "/t/431?view=ticket"
    && p.d.getElementById("obeya-sheet").open && !!p.byText("#obeya-sheet .obeya-sheet-sec h3", "Actions") && /#431/.test(p.d.querySelector("#obeya-topic").textContent));
  check("an epic's chat, by its chat id, keeps one address", await at("/c/dk4m6de2h") === "/t/421" && /Dark mode/.test(p.d.querySelector("#obeya-topic b").textContent));
  check("a line in a chat", await at("/t/427#m-3") === "/t/427#m-3" && /ready for review/.test(p.d.querySelector(".obeya-found").textContent));
  check("the board with a plan proposed", await at("/?view=milestones&plan=auto") === "/?view=milestones&plan=auto" && !!p.byText("#obeya-sheet .obeya-plan-banner", "Nothing is saved until you apply"));
  check("the commands", await at("/?view=commands") === "/?view=commands" && !!p.byText(".obeya-cmd-row", "/check"));
  check("a list, sorted and filtered", await at("/?list=stage&stage=review&sort=title&dir=desc&filter=dark") === "/?list=stage&stage=review&sort=title&dir=desc&filter=dark"
    && p.d.getElementById("obeya-list").open && p.all("#obeya-list-body tbody tr").length === 1 && /Charts read in dark/.test(p.d.getElementById("obeya-list-body").textContent));
  const list = async (route, title) => await at(route) === route && p.d.getElementById("obeya-list").open
    && p.d.getElementById("obeya-list-title").textContent.includes(title) && p.all("#obeya-list-body tbody tr").length > 0;
  check("a release's tickets", await list("/?list=release&release=next&sort=n&dir=asc", "0.10"));
  check("every chat", await list("/?list=chats&sort=at&dir=asc", "All chats"));
  check("tickets one opened", await list("/?list=recent&sort=t&dir=desc", "Tickets you opened"));
  check("what needs one", await list("/?list=needs&sort=at&dir=desc", "Needs you"));
  check("everything a search found in one's chats", await list("/?list=search&in=chats&sort=at&dir=asc&q=track", "in your chats"));
  p.goto("/?list=search&q=track"); await p.wait(800);
  check("a search's list names one's chats first", p.d.getElementById("obeya-list").open && p.d.getElementById("obeya-list-title").textContent.includes("in your chats"));
  check("search results", await at("/?q=slow", 200) === "/?q=slow" && p.all("#obeya-results .obeya-hit").some((h) => /Faster first load/.test(h.textContent)));
  check("a chat that is not here says so", await at("/c/zzzzzzzz2", 200) === "/c/zzzzzzzz2" && /This chat is not here/.test(p.d.getElementById("obeya-stream").textContent));
  check("unknown keys drop out", await at("/t/431?view=nothing&x=1") === "/t/431");
  p.goto("/"); await p.wait(100);
  p.byText("#obeya-chats .obeya-row", "Weekly report by email").click(); await p.wait(100);
  p.d.querySelector(".obeya-topic-open").click(); await p.wait(600);
  const before = p.route();
  p.reload(); await p.wait(800);
  check("a view reached by clicking survives a reload", before === "/c/wk7r3p2tm?view=ticket" && p.route() === before && p.d.getElementById("obeya-sheet").open && /Weekly report by email/.test(p.d.getElementById("obeya-sheet").textContent));
});

scenario("back and forward go between views", async (p, check) => {
  await p.wait(100);
  p.byText("#obeya-attn .obeya-row", "#431").click(); await p.wait(1000);
  p.d.querySelector(".obeya-topic-open").click(); await p.wait(600);
  p.back(); await p.wait(200);
  check("back closes the view", p.route() === "/t/431" && !p.d.getElementById("obeya-sheet").open);
  p.back(); await p.wait(200);
  check("back again returns to the new chat", p.route() === "/" && !!p.d.querySelector("#obeya-stream .obeya-hello"));
  p.forward(); await p.wait(200);
  check("forward goes to the ticket's chat", p.route() === "/t/431" && /#431/.test(p.d.querySelector("#obeya-topic").textContent));
  p.forward(); await p.wait(800);
  check("and to its view", p.route() === "/t/431?view=ticket" && p.d.getElementById("obeya-sheet").open);
  p.d.querySelector("#obeya-sheet .obeya-close").click(); await p.wait(50);
  p.d.getElementById("obeya-pins-btn").click(); await p.wait(500);
  p.byText("#obeya-mega .obeya-btn", "View all chats").click(); await p.wait(500);
  check("a list opened", p.route().startsWith("/t/431?list=chats") && p.d.getElementById("obeya-list").open);
  p.back(); await p.wait(200);
  check("back closes the list", p.route() === "/t/431" && !p.d.getElementById("obeya-list").open);
});
