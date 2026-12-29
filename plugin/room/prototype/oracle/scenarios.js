// The oracle's scenarios: the prototype's behaviour, named, with checks.
//
// Each scenario acts as a person would (clicks, types, waits for the helper)
// and checks what the page shows, only through `p`, the page a driver gives:
//
//   p.d, p.w            the document and window in view
//   p.all(sel)          every element matching
//   p.byText(sel, text) the first matching element whose text includes text
//   p.say(text)         send a message from the box, once the page is quiet
//   p.type(text)        type into the box, as for autocomplete
//   p.search(word)      search, wait for the results, return the hits
//   p.copied            what was copied, last last
//   p.route()           the view's address, as the built page has it under
//                       its base: "/t/431?view=ticket"
//   p.goto(route, sample) open a fresh page at an address, once it is drawn;
//                       with sample "first-sign-in", of a person not yet
//                       offered the tour;
//                       with sample "no-releases", in a fresh world of a
//                       factory that plans no releases; with
//                       "presses-unread", of a board answer that leaves
//                       the release presses out (D24); with "rolling", of a factory
//                       whose releases roll on their own (D13), and with
//                       "rolled", one whose patch was prepared on its own
//                       a while ago, once #440 moved on to 0.9; with
//                       "plugin", of a factory whose plugin "Spec
//                       interview" shapes every turn and adds a phase,
//                       audit-review, that #457 is in (D28, D32); with "blueprint", of
//                       #443's drafted blueprint whose question waits, and
//                       with "blueprint-stale", the same with a reply to the
//                       planner sent long ago and not acted on yet (D16);
//                       with "debug", of an installation whose debug output
//                       is on, and with "debug-nofile", the same for a
//                       person who may not file it as an issue (D17); with
//                       "labels-only", of a factory kept by labels alone,
//                       with no press on a ticket and no releases (D25); with
//                       "search-unread", of a search of the person's chats
//                       that cannot be read; with "changes-unread", of
//                       #424, whose pull requests industry could not read;
//                       with "left-out", of answers that leave #455 and
//                       #456 out, #444 unread and #424's pull requests read
//                       in part (OB-66); with "stream-lost", of industry's
//                       stream out of reach for REACH.out; with
//                       "releases-unread", of releases that cannot be read
//                       beside tickets that can (OB-57); with
//                       "board-refused", of releases refused with the
//                       board beside the error (OB-107); with "comment-lost", of
//                       a comment that is posted while its answer is lost,
//                       and that the ticket shows only later (D54)
//   p.reload()          reload the page at its address, once it is drawn
//   p.back(), p.forward() the browser's buttons
//
// and the waits of the kit's poll.js. A scenario waits for the state it is about to
// press or read, never for a fixed time: the pages answer on their own
// clock, and a slow machine stretches it.
//
//   p.until(cond)       cond's value once it is truthy, or at the deadline
//   p.find(sel, text)   p.byText once it finds something
//   p.one(sel)          the first element matching, once there is one
//   p.press(sel, text)  press the first enabled match, once the page is quiet
//   p.quiet()           once the page has no call out and has heard nothing
//                       new for a moment
//   p.reply(text)       the helper's answer to the person's message with text
//   p.drawn()           once nothing is drawn as loading
//   p.wait(ms)          a fixed wait, only for what must not happen
//
// A wait on the product's own clock (a hold, the tour's lag, the sample
// news) takes its deadline from the product's constant, in product.js.
//
// The std4 oracle kit runs them: the prototype in jsdom, and with
// `npm run test:both` the built view under its fake host too. The prototype
// is the reference unless a decision in docs/decisions.md changes it first.

import { scenario, designed, traverse } from "./kit/scenario.js";
import { DEADLINE } from "./kit/poll.js";
import { HOLD, LAG, REACH, newsAt } from "./product.js";


// ---- The page ----

scenario("the brand and the greeting", async (p, check) => {
  await p.until(() => p.d.querySelector(".obeya-hello h1") && p.all("#obeya-attn .obeya-row").length >= 3);
  check("page title", p.d.title === "Tehas obeya");
  check("logo and logotype, with no product tag", !!p.d.querySelector(".mark .obeya-logo") && !!p.d.querySelector(".mark .obeya-wordmark") && !p.d.querySelector(".mark small"));
  const repo = p.d.getElementById("obeya-repo");
  check("the repository's name beside the wordmark, read from a ticket's address", !!repo && repo.parentElement === p.d.querySelector(".mark")
    && repo.previousElementSibling === p.d.querySelector(".mark .obeya-wordmark") && await p.until(() => repo.textContent === "acme-web"));
  check("greets the person by login", /, @alice\.$/.test(p.d.querySelector(".obeya-hello h1").textContent));
  check("the foot names the release", /^tehas industry v\d+\.\d+\.\d+$/.test(p.d.querySelector("body > .foot").textContent));
  check("needs you lists three things", p.all("#obeya-attn .obeya-row").length >= 3);
});

// ---- The host ----
//
// The room is a view in its host's frame. The host tells it where it shows
// (the context it answers each ready with) and carries every read and
// press to the room's annex (request and subscribe on the port). Both
// targets play a host the scenarios can ask: `p.w.obeyaHost`, with the
// `context` it sent, what the room `said` on the port, and `skew()`, which
// makes the annex refuse the framed version from then on, as a newer
// version would.

/** The room's calls on its port: each request and subscribe it sent. @param {any} host */
const callsOf = (host) => host.said.filter((m) => m.type === "request" || m.type === "subscribe");

scenario("the room takes its factory, theme and locale from its host", async (p, check) => {
  const host = await p.until(() => p.w.obeyaHost && p.w.obeyaHost.context && p.w.obeyaHost);
  await p.until(() => p.d.querySelector(".obeya-hello h1"));
  await p.drawn();
  const c = host.context;
  check("the host names the factory, the theme and the locale", c.part === "acme-web" && c.theme === "light" && c.locale === "en-GB");
  check("the page speaks the host's locale", p.d.documentElement.lang === c.locale);
  check("the page wears the host's theme", p.d.documentElement.dataset.theme === c.theme);
  check("its own address names no factory", !p.w.location.href.includes(c.part));
  check("it reads the person and the tickets of the host's factory",
    callsOf(host).some((m) => m.method === "GET" && m.path === "f/" + c.part + "/state")
    && callsOf(host).some((m) => m.method === "GET" && m.path === "f/" + c.part + "/tickets"));
  check("every call stays in the host's factory", callsOf(host).length > 0 && callsOf(host).every((m) => m.path.startsWith("f/" + c.part + "/")));
});

scenario("the room reads and presses only through its host, at addresses of its annex", async (p, check) => {
  const host = await p.until(() => p.w.obeyaHost && p.w.obeyaHost.context && p.w.obeyaHost);
  await p.until(() => p.d.querySelector(".obeya-hello h1"));
  await p.drawn();
  await p.press("#obeya-tasks-btn");
  const anchor = await p.until(() => p.d.querySelector("#obeya-mega .obeya-anchor"));
  anchor.click();
  check("the press is made", await p.until(() => !p.d.getElementById("obeya-dock").hidden));
  const put = await p.until(() => callsOf(host).find((m) => m.type === "request" && m.method === "PUT" && m.path === "f/acme-web/anchors"));
  check("the press went to the host as a request with its body", !!put && !!put.body && put.body.tasks === true);
  check("no call names an address of its own: relative, no scheme, no host",
    callsOf(host).every((m) => typeof m.path === "string" && /^[A-Za-z0-9]/.test(m.path) && !m.path.includes("://") && !m.path.includes("..")));
  check("each call carries its own id", new Set(callsOf(host).map((m) => m.id)).size === callsOf(host).length);
});

designed("the room's live news comes through its host's stream", "the room's stream is mounted with the unit that turns on the news", async (p, check) => {
  const host = await p.until(() => p.w.obeyaHost && p.w.obeyaHost.context && p.w.obeyaHost);
  await p.drawn();
  check("the live news is a subscribe under the host's factory",
    !!(await p.until(() => callsOf(host).find((m) => m.type === "subscribe" && m.path === "f/acme-web/live"))));
});

scenario("its host serves a newer version: the room says so plainly, and the reload is the host's", async (p, check) => {
  const host = await p.until(() => p.w.obeyaHost && p.w.obeyaHost.context && p.w.obeyaHost);
  await p.until(() => p.d.querySelector(".obeya-hello h1"));
  await p.drawn();
  check("no note while the annex serves this version", p.d.querySelector(".obeya-reload")?.hidden !== false);
  // From now on the annex refuses the version the room was loaded as:
  // its open streams end so, and so does the next press.
  host.skew();
  await p.press("#obeya-tasks-btn");
  (await p.until(() => p.d.querySelector("#obeya-mega .obeya-anchor"))).click();
  const note = await p.until(() => { const n = p.d.querySelector(".obeya-reload"); return n && !n.hidden ? n : null; });
  check("the room says a newer version is ready", !!note && note.textContent.trim() === "A newer version is ready.");
  check("the note is a status, said aloud", !!note && note.getAttribute("role") === "status");
  // The host draws its own note outside the frame, with the reload press
  // that hands the page over: the room's note is the words alone.
  check("the room offers no reload of its own", !!note && note.querySelectorAll("button, a").length === 0
    && !p.all("button").some((b) => b.textContent.trim() === "Reload"));
  // The refused press says nothing of its own: the note already says why.
  await p.quiet();
  const toast = p.d.getElementById("obeya-toast");
  check("the refused press says nothing of its own", toast.hidden && toast.textContent === "");
  check("and nothing was anchored", p.d.getElementById("obeya-dock").hidden);
});

// ---- The wizard ----

designed("the wizard splits an idea and files it", "not built yet", async (p, check) => {
  await p.press(".obeya-start", "Start a new ticket");
  check("asks idea or problem", !!await p.find(".obeya-say.obeya-bot .obeya-msg", "Is this an idea"));
  await p.press(".obeya-choice", "An idea");
  await p.find(".obeya-say.obeya-bot .obeya-msg", "What should it do?");
  await p.say("A search box for finding tickets");
  await p.press(".obeya-choice", "No, something new");
  check("draft split into sub-tickets", await p.until(() => p.all(".obeya-draft .obeya-subs > li").length === 3));
  const file = await p.find(".obeya-draft .obeya-btn.obeya-primary", "File");
  check("file button counts the tickets, names no tracker", file && file.textContent === "File 4 tickets");
  const filing = await p.press(".obeya-draft .obeya-btn.obeya-primary", "File");
  check("filing shows it is busy", filing.getAttribute("aria-busy") === "true");
  const filed = await p.find(".obeya-note", "and 3 sub-tickets");
  check("filed with its sub-tickets", !!filed);
  check("new numbers are free ones", !!filed && !/#(44[3-9]|45[0-7])\b/.test(filed.textContent));
  check("says it joins the backlog", !!await p.find(".obeya-say.obeya-bot .obeya-msg", "backlog"));
});

designed("a choice pressed the moment it shows is taken", "not built yet", async (p, check) => {
  await p.press(".obeya-start", "Start a new ticket");
  // At once, not once the page is quiet: the person presses what they see,
  // and the chat may still be changing in ways the choice does not hang on.
  const idea = await p.until(() => p.all(".obeya-choice").find((e) => e.textContent.includes("An idea") && !e.disabled));
  if (!idea) throw new Error("no choice to press");
  idea.click();
  const elsewhere = () => p.all(".obeya-toast").find((t) => !t.hidden && t.textContent.includes("another window"));
  const after = await p.until(() => elsewhere() || p.byText(".obeya-say.obeya-bot .obeya-msg", "What should it do?"));
  check("nothing says the chat changed elsewhere", !elsewhere());
  check("the helper answers the choice", !!after && !after.classList.contains("obeya-toast"));
});

designed("filing into an epic counts only what is filed", "not built yet", async (p, check) => {
  await p.press("#obeya-chats .obeya-row", "Search box for tickets");
  await p.press(".obeya-choice", "Yes, add it to #430");
  check("draft split into sub-tickets", await p.until(() => p.all(".obeya-draft .obeya-subs > li").length === 3));
  const file = () => p.byText(".obeya-draft .obeya-btn.obeya-primary", "File");
  const says = (text) => p.until(() => file()?.textContent === text);
  check("joining an epic files no parent, so the press counts the sub-tickets", await says("File 3 tickets"));
  const tick = async (i) => { await p.quiet(); p.all(".obeya-draft .obeya-subs input[type=checkbox]")[i].click(); };
  await tick(2);
  check("unticking one counts one less", await says("File 2 tickets"));
  await tick(1);
  check("one sub-ticket is one ticket", await says("File the ticket"));
  await tick(1);
  await says("File 2 tickets");
  await p.press(".obeya-draft .obeya-btn.obeya-primary", "File");
  const filed = await p.find(".obeya-note", "filed 2 sub-tickets of epic #430");
  check("files the sub-tickets into the epic, with no parent", !!filed && (filed.textContent.match(/#\d+/g) || []).length === 3);
  const named = await p.find(".obeya-say.obeya-bot .obeya-md", "Filed as #");
  check("names the sub-tickets it filed", !!named && / and #\d+\. They are taken in order/.test(named.textContent));
  check("says they are part of the epic", !!await p.find(".obeya-say.obeya-bot .obeya-msg", "part of epic"));
  check("the chat is now about the epic", !!await p.until(() => p.d.querySelector('#obeya-topic .obeya-topic-open[title="Open the epic"]')));
});

designed("a large request is drafted as an epic with its tasks in the first answer", "not built yet", async (p, check) => {
  await p.drawn();
  const asked = "Add a team calendar: show each person's days off, let people add their own, warn when half the team is away, and show it on the dashboard";
  await p.say(asked);
  const said = await p.find(".obeya-say.obeya-bot .obeya-msg", "piece of work");
  check("the first answer recommends an epic and names its size", !!said && /drafted as an epic of 4 tickets, built in this order/.test(said.textContent));
  check("it asks no question first", !p.d.querySelector(".obeya-choices:not(.obeya-offer) button"));
  check("the draft holds the tasks in the order they are built", await p.until(() => p.all(".obeya-draft .obeya-subs > li").length === 4)
    && p.all(".obeya-draft .obeya-subs > li label")[0].textContent.includes("Show each person's days off")
    && p.all(".obeya-draft .obeya-subs > li label")[3].textContent.includes("Show it on the dashboard"));
  const texts = p.all(".obeya-draft .obeya-subs > li details.obeya-sub-text");
  check("each task says what it is and when it is done, folded", texts.length === 4 && texts.every((x) => !x.open
    && x.querySelector("summary").textContent === "What and Done when" && /What/.test(x.textContent) && /Done when/.test(x.textContent)));
  const file = await p.find(".obeya-draft .obeya-btn.obeya-primary", "File");
  check("the epic's own text says what and when it is done", !!p.byText(".obeya-draft-body", "What: " + asked + ".")
    && !!p.byText(".obeya-draft-body", "Done when: it works the way you described."));
  check("the epic and its tasks are filed by one press", !!file && file.textContent === "File 5 tickets");
  await p.wait(300);
  check("nothing is filed until it is pressed", !p.byText(".obeya-note", "filed"));
});

designed("a small request stays one ticket, and the helper says so", "not built yet", async (p, check) => {
  await p.drawn();
  await p.say("Add a print button to each ticket");
  const said = await p.find(".obeya-say.obeya-bot .obeya-msg", "piece of work");
  check("says it is one piece of work, so one ticket", !!said && /one piece of work, so it stays one ticket/.test(said.textContent));
  const file = await p.find(".obeya-draft .obeya-btn.obeya-primary", "File");
  check("a single ticket, with no sub-tickets", !!file && file.textContent === "File the ticket" && !p.all(".obeya-draft .obeya-subs > li").length);
  check("the draft says what is asked", !!p.byText(".obeya-draft-body", "print button"));
});

designed("a request with \"and\" but no list of parts stays one ticket", "not built yet", async (p, check) => {
  await p.drawn();
  await p.say("Make the logo bigger and bolder");
  const said = await p.find(".obeya-say.obeya-bot .obeya-msg", "piece of work");
  check("says it is one piece of work, so one ticket", !!said && /one piece of work, so it stays one ticket/.test(said.textContent));
  const file = await p.find(".obeya-draft .obeya-btn.obeya-primary", "File");
  check("a single ticket, not split at the and", !!file && file.textContent === "File the ticket" && !p.all(".obeya-draft .obeya-subs > li").length);
  check("its text says what and when it is done", !!p.byText(".obeya-draft-body", "What: Make the logo bigger and bolder.")
    && !!p.byText(".obeya-draft-body", "Done when: it works the way you described."));
});

// ---- The assistant and the ticket view ----

designed("a ticket's chat, its view and a press", "not built yet", async (p, check) => {
  await p.press("#obeya-attn .obeya-row", "#431");
  check("progress line in the chat", !!await p.one("#obeya-progress .obeya-progress-in.obeya-compact"));
  await p.press(".obeya-topic-open");
  check("the ticket view has text and comments", await p.until(() => !!p.byText("#obeya-sheet .obeya-sheet-sec h3", "Ticket") && !!p.byText("#obeya-sheet .obeya-sheet-sec h3", "Comments")));
  check("its actions are there too, with no heading", !p.byText("#obeya-sheet .obeya-sheet-sec h3", "Actions") && !!await p.find("#obeya-sheet .obeya-sheet-pin .obeya-t-actions .obeya-btn.obeya-primary", "Try again"));
  await p.press("#obeya-sheet .obeya-close");
  check("the view closes", await p.until(() => !p.d.getElementById("obeya-sheet").open));
  await p.press("#obeya-presses .obeya-btn", "Try again");
  check("the thread notes the press", !!await p.find(".obeya-note", "pressed try again on #431"));
  check("the status change is said in the thread", !!await p.find(".obeya-say.obeya-bot .obeya-change", "Production"));
  check("frozen while built", !!await p.one("#obeya-progress .obeya-frozen"));
});

// The two places a link from outside names (D52), and the front.
scenario("a link opens the room at one ticket, at the milestones, or at its front", async (p, check) => {
  const sheet = () => p.d.getElementById("obeya-sheet"), title = () => p.d.getElementById("obeya-sheet-title")?.textContent || "";
  await p.goto("/t/431?view=ticket");
  check("the ticket is open", await p.until(() => sheet().open && /#431/.test(title())));
  check("and the address names it", p.route() === "/t/431?view=ticket");
  await p.goto("/?view=milestones");
  check("the milestones are open", await p.until(() => sheet().open && /Milestones/.test(title())));
  check("and the address names them", p.route() === "/?view=milestones");
  await p.goto("/");
  check("with neither named, the room is at its front", !!await p.one(".obeya-hello") && !sheet().open);
});

designed("the ticket view pins its progress and actions between its head and its text", "not built yet", async (p, check) => {
  await p.goto("/t/431?view=ticket");
  const pin = await p.until(() => p.d.querySelector("#obeya-sheet .obeya-sheet-pin") && p.byText("#obeya-sheet .obeya-sheet-pin .obeya-btn", "Try again") && p.d.querySelector("#obeya-sheet .obeya-sheet-pin"));
  const head = p.d.querySelector("#obeya-sheet .obeya-sheet-head"), body = p.d.querySelector("#obeya-sheet .obeya-sheet-body");
  check("one block, right after the head and before the part that scrolls", !!pin && pin.previousElementSibling === head && pin.nextElementSibling === body && !body.contains(pin));
  check("the compact tracker first", !!pin && pin.firstElementChild?.matches(".obeya-progress") && !!pin.querySelector(".obeya-progress-in.obeya-compact .obeya-line"));
  const row = pin && pin.querySelector('.obeya-t-actions[role="group"][aria-label="Actions"]');
  check("then the presses, with no heading", !!row && row === pin.lastElementChild && !pin.querySelector("h3") && !!p.byText("#obeya-sheet .obeya-sheet-pin .obeya-btn", "Prioritize") && /Ships with epic #430 in 0\.10/.test(row.textContent));
  check("and no Progress section below", !p.byText("#obeya-sheet .obeya-sheet-sec h3", "Progress") && !!p.byText("#obeya-sheet .obeya-sheet-body .obeya-sheet-sec h3", "Ticket"));
  await p.press("#obeya-sheet .obeya-sheet-pin .obeya-btn", "Try again");
  check("a press there closes the view", await p.until(() => !p.d.getElementById("obeya-sheet").open && p.route() === "/t/431"));
  check("and the chat notes it", !!await p.find(".obeya-note", "pressed try again on #431"));
  // Where there is more to say, as for a ticket ready to merge, it folds
  // under the tracker.
  await p.goto("/t/424?view=ticket");
  const more = await p.one("#obeya-sheet .obeya-sheet-pin > .obeya-progress > details.obeya-pin-more");
  check("the details folded under the tracker", !!more && !more.open && more.firstElementChild?.matches("summary") && more.firstElementChild.textContent === "Details"
    && !!more.querySelector(".obeya-detail") && more.previousElementSibling?.matches(".obeya-progress-in.obeya-compact"));
  // Shipped: only Prioritize is left, and nothing says there is nothing else.
  await p.goto("/t/422?view=ticket");
  const done = await p.until(() => p.d.querySelector("#obeya-sheet .obeya-sheet-pin .obeya-t-actions") && p.d.querySelector("#obeya-sheet .obeya-sheet-pin"));
  const left = done ? [...done.querySelector(".obeya-t-actions").children].filter((x) => !x.matches(".obeya-more")).map((x) => x.textContent.trim()) : [];
  check("a shipped ticket has only Prioritize, and no word that there is nothing to do (" + left.join("|") + ")", left.join("|") === "Prioritize" && !/Nothing to do/.test(p.d.getElementById("obeya-sheet").textContent));
});

// ---- A comment from the ticket view, with no chat (D54) ----

/** Opens the ticket view of `n` at its own address and gives its place for a comment. */
async function commentPlace(p, n, sample) {
  await p.goto("/t/" + n + "?view=ticket", sample);
  return p.one("#obeya-sheet .obeya-comment-form");
}
/** The words in the place for a comment, as typed. */
function writeComment(p, words) {
  const area = p.d.querySelector("#obeya-sheet .obeya-comment-words");
  area.value = words;
  area.dispatchEvent(new p.w.Event("input", { bubbles: true }));
}
const commentWords = (p) => p.d.querySelector("#obeya-sheet .obeya-comment-words")?.value;
const commentsWith = (p, words) => p.all("#obeya-sheet .obeya-comment").filter((c) => c.querySelector(".obeya-comment-text")?.textContent.trim() === words);

scenario("a person writes a comment on a ticket from its view, with no chat", async (p, check) => {
  const form = await commentPlace(p, 432);
  const area = form && form.querySelector("textarea");
  check("the ticket view has a place to write a comment, with a label of its own", !!area && area.required && form.querySelector("label")?.htmlFor === area.id && form.querySelector("label").textContent === "Write a comment");
  check("and says whose words they will be", /posted on the ticket as yours/.test(form.querySelector(".obeya-comment-lead").textContent));
  writeComment(p, "   ");
  await p.press("#obeya-sheet .obeya-comment-form .obeya-btn", "Post the comment");
  check("with no words nothing is sent", !p.d.querySelector('#obeya-sheet .obeya-comment-form [aria-busy="true"]') && !p.d.querySelector("#obeya-sheet .obeya-comment"));
  const words = "Search should also find closed tickets.";
  writeComment(p, words);
  await p.press("#obeya-sheet .obeya-comment-form .obeya-btn", "Post the comment");
  const mine = await p.until(() => commentsWith(p, words)[0]);
  check("posted, it is among the comments as the person's", !!mine && /alice/.test(mine.querySelector(".obeya-comment-head")?.textContent || ""));
  check("the view stays open, with its box empty for the next", await p.until(() => p.d.getElementById("obeya-sheet").open && commentWords(p) === ""));
  await commentPlace(p, 427);
  const go = await p.until(() => p.byText("#obeya-sheet .obeya-comment-form .obeya-btn", "Post the comment"));
  check("while the factory works on a ticket the press is off, and says why", go.disabled && /Comments wait until it stops/.test(p.d.querySelector("#obeya-sheet .obeya-comment-lead").textContent));
});

scenario("a comment is offered as the answer where a ticket waits for a person", async (p, check) => {
  const lead = () => p.d.querySelector("#obeya-sheet .obeya-comment-lead").textContent;
  const title = () => p.d.querySelector("#obeya-sheet .obeya-comment-form label").textContent;
  await commentPlace(p, 431);
  check("stopped: the place is the answer's", title() === "Answer on the ticket" && /stopped and waits for a person/.test(lead()));
  check("and it does not say that a comment starts the work again", /does not start it again; Try again does/.test(lead()));
  await commentPlace(p, 418);
  check("a question of the factory's: the words are its answer", title() === "Answer the factory's question" && /reads them as the answer/.test(lead()));
  await commentPlace(p, 435);
  check("a question of the millwright's: it is shown over the words", title() === "Answer the millwright" && /Merge as it is, or wait for a fix/.test(p.d.querySelector("#obeya-sheet .obeya-comment-asks")?.textContent || ""));
  await p.press("#obeya-sheet .obeya-comment-options .obeya-btn", "Wait for a fix");
  check("a choice goes into the box, and is not sent by itself", commentWords(p) === "Wait for a fix" && !commentsWith(p, "Wait for a fix").length);
  await p.press("#obeya-sheet .obeya-comment-foot .obeya-btn", "Post the answer");
  check("pressed, it is on the ticket", !!await p.until(() => commentsWith(p, "Wait for a fix")[0]));
  check("and the question is asked no more", await p.until(() => !p.d.querySelector("#obeya-sheet .obeya-comment-asks:not([hidden])") && title() === "Write a comment"));
});

scenario("a comment whose answer is lost is not posted twice", async (p, check) => {
  await commentPlace(p, 432, "comment-lost");
  const words = "Search should also find closed tickets.";
  writeComment(p, words);
  await p.press("#obeya-sheet .obeya-comment-form .obeya-btn", "Post the comment");
  const said = await p.find("#obeya-sheet .obeya-comment-said", "It is not known yet whether the comment is posted");
  check("a lost answer is said as not known, never as not posted", !!said && !/not posted\./.test(said.textContent));
  check("the words stay", commentWords(p) === words && !commentsWith(p, words).length);
  await p.press("#obeya-sheet .obeya-close");
  await p.until(() => !p.d.getElementById("obeya-sheet").open);
  await p.press(".obeya-topic-open");
  check("also when the view is closed and opened again", await p.until(() => commentWords(p) === words && !!p.byText("#obeya-sheet .obeya-comment-form .obeya-btn", "Check and post")));
  await p.press("#obeya-sheet .obeya-comment-form .obeya-btn", "Check and post");
  check("pressed again, it is on the ticket once", !!await p.until(() => commentsWith(p, words)[0]) && commentsWith(p, words).length === 1);
  check("and the box is empty", await p.until(() => commentWords(p) === ""));
});

// A blueprint reads only a ticket's title and text, so a point settled in the
// chat goes into the text only by the person's press, shown first.
designed("a point agreed in the chat is added to the ticket's text by a press", "not built yet", async (p, check) => {
  await p.goto("/t/444");
  await p.find(".obeya-say.obeya-bot .obeya-msg", "#444");
  const first = "An empty list should say what to do next";
  await p.say(first);
  const offer = await p.reply(first);
  check("the helper says a blueprint would not see it, and that it ends a go-ahead", !!offer && /blueprint would not see it/.test(offer.textContent) && /ends any earlier go-ahead/.test(offer.textContent));
  const adds = await p.one(".obeya-adds");
  check("the words it adds show before the press", !!adds && adds.textContent.includes("Agreed in the chat") && adds.querySelector("blockquote")?.textContent === first + ".");
  check("nothing is written before the press", !p.byText(".obeya-note", "added a point"));
  await p.press(".obeya-choice", "Add to the ticket");
  check("the thread notes it", !!await p.find(".obeya-note", "added a point to #444's text"));
  const second = "Each empty list should have one button to start";
  await p.say(second);
  await p.reply(second);
  await p.press(".obeya-choice", "Add to the ticket");
  await p.until(() => p.all(".obeya-note").filter((n) => n.textContent.includes("added a point to #444's text")).length === 2);
  await p.press(".obeya-topic-open");
  const text = await p.until(() => {
    const t = p.d.querySelector("#obeya-sheet .obeya-sheet-text");
    return t && t.textContent.includes(second) ? t : null;
  });
  const heads = text ? [...text.querySelectorAll("h3, h4")].filter((h) => h.textContent === "Agreed in the chat") : [];
  const items = text ? [...text.querySelectorAll("li")].map((li) => li.textContent) : [];
  check("the ticket view shows both points under one heading", heads.length === 1 && items.includes(first + ".") && items.includes(second + "."));
  check("the earlier text is kept", !!text && text.textContent.includes("Friendlier empty states"));
  p.d.querySelector("#obeya-sheet .obeya-close").click();
  await p.until(() => !p.d.getElementById("obeya-sheet").open);
  // #428's epic has a ticket being built, so its text is frozen too (A13).
  await p.goto("/t/428");
  await p.find(".obeya-say.obeya-bot .obeya-msg", "#428");
  const frozen = "The scope step should say what is left out";
  await p.say(frozen);
  const no = await p.reply(frozen);
  const said = no && (no.querySelector(".obeya-md") || no).textContent.trim();
  check("refused while its epic is being worked on, in a plain sentence", said === "#428 is frozen while its epic is being worked on, so its text stays as it is until that ends.");
  check("and no press is offered", !p.all(".obeya-choice").some((b) => b.textContent.includes("Add to the ticket")));
});

// ---- Frozen work: answered at once, never paused (D6) ----

const answerText = (m) => (m ? (m.querySelector(".obeya-md") || m).textContent.trim() : "");

designed("a question about work being built is answered at once and says it cannot be paused", "not built yet", async (p, check) => {
  await p.goto("/t/440");
  await p.find(".obeya-say.obeya-bot .obeya-msg", "#440");
  const q = "How far along is it?";
  await p.say(q);
  const a = await p.reply(q);
  const text = answerText(a);
  const mine = p.all(".obeya-msg.obeya-me").filter((m) => m.textContent.includes(q)).pop();
  check("the question is not kept for later", !!mine && !mine.classList.contains("obeya-queued"));
  check("it says where the work stands and that it cannot be paused (" + text + ")", /step 6 of 11/.test(text) && /cannot be paused/.test(text));
  const h = text.match(/at least (\d+) hours/);
  check("an estimate of at least three hours, five in the sample", !!h && +h[1] >= 3 && +h[1] === 5);
  check("that may take longer, with no time of day or date", /It may take longer/.test(text) && !/\b(today|tomorrow|day or two|\d+:\d\d)\b/i.test(text));
});

designed("an estimate for work whose blueprint is drawn", "not built yet", async (p, check) => {
  await p.goto("/t/429");
  await p.find(".obeya-say.obeya-bot .obeya-msg", "#429");
  const band = await p.one("#obeya-progress .obeya-frozen p b");
  check("the band says its blueprint is drawn (" + (band ? band.textContent : "") + ")", !!band && band.textContent === "#429 is frozen while its blueprint is drawn.");
  const now = await p.one("#obeya-progress .obeya-line .obeya-sn.obeya-now b");
  check("the progress line names the stage Blueprint", !!now && now.textContent === "Blueprint");
  const q = "When will it be done?";
  await p.say(q);
  const text = answerText(await p.reply(q));
  check("its blueprint is being drawn, cannot be paused, at least 5 hours (" + text + ")", /#429's blueprint is being drawn/.test(text) && /cannot be paused/.test(text) && /at least 5 hours/.test(text));
  // Before the sample news moves #429 on to be built.
  p.d.getElementById("obeya-milestones").click();
  await p.press("#obeya-mega .obeya-btn", "Open the Milestones view");
  check("on the board it reads Frozen while blueprinted", await p.until(() => p.all("#obeya-sheet .obeya-board-card").some((x) => x.querySelector(".obeya-bc-title .obeya-id")?.textContent === "#429" && /Frozen while blueprinted$/.test(x.querySelector(".obeya-bc-frozen")?.textContent.trim() || ""))));
  await p.press("#obeya-sheet .obeya-close");
  await p.until(() => !p.d.getElementById("obeya-sheet").open);
});

designed("frozen work says it cannot be paused", "not built yet", async (p, check) => {
  await p.goto("/t/440");
  const band = await p.one("#obeya-progress .obeya-frozen p");
  check("the band says it cannot be paused, and to ask how it goes (" + (band ? band.textContent : "") + ")", !!band
    && band.textContent === "#440 is frozen while it is being built. It cannot be paused or held until the work is done. Ask here how it is going; a change you ask for is kept and answered when the work is done.");
  const hold = await p.find("#obeya-presses .obeya-btn", "Hold");
  // How it is drawn, greyed and set apart, is the shell's own look: jsdom
  // reads the fact of it, not the drawing.
  check("Hold is off", !!hold && hold.disabled);
  const view = await p.find("#obeya-progress .obeya-frozen .obeya-btn", "View session");
  check("the band offers to view the session", !!view);
  if (view) {
    view.click();
    const log = await p.until(() => { const l = p.d.querySelector("dialog.obeya-session[open] .obeya-session-log"); return l && /\[step 8 of 11\] checking the page/.test(l.textContent) ? l : null; });
    check("the session shows the work's console, to its latest line", !!log && /work-440-1: started on #440/.test(log.textContent));
    check("it says the work goes on", /^Live/.test(p.d.querySelector("dialog.obeya-session .obeya-sheet-meta")?.textContent || ""));
    p.d.querySelector("dialog.obeya-session .obeya-close")?.click();
    check("it closes", await p.until(() => !p.d.querySelector("dialog.obeya-session")));
  }
  // Under jsdom the page's box can keep its first words on the very first
  // load of a fresh world, so it is read once the page is loaded again.
  await p.reload();
  check("the box asks how it is going", await p.until(() => p.d.getElementById("obeya-box")?.placeholder === "Ask how the work on #440 is going"));
});

designed("the seeded answer about #427 gives no hopeful date", "not built yet", async (p, check) => {
  await p.goto("/t/427");
  const m = await p.find(".obeya-say.obeya-bot .obeya-msg", "at least 5 hours");
  check("the answer gives the estimate", !!m && /cannot be paused/.test(m.textContent));
  check("and no day or two", !p.byText(".obeya-say.obeya-bot .obeya-msg", "day or two"));
});

// ---- A change to what a ticket does (D6) ----

designed("a ticket's chat answers what the ticket does, from its text", "not built yet", async (p, check) => {
  await p.goto("/t/443");
  await p.find(".obeya-say.obeya-bot .obeya-msg", "#443");
  const q = "What does it do?";
  await p.say(q);
  const text = answerText(await p.reply(q));
  check("it quotes the text (" + text + ")", text === "#443's text says: \u201cTicket page shows who asked.\u201d It is done when \u201cIt works the way it is described here.\u201d");
  check("and offers no press and makes no note", !p.all(".obeya-choice").some((b) => /Change the ticket|Add to the ticket/.test(b.textContent)) && !p.byText(".obeya-note", "#443"));
});

/** Asks for a change on the ticket chat in view; the helper's answer. */
async function askChange(p, text) {
  await p.say(text);
  return p.reply(text);
}

designed("a change to what a ticket does is shown first, and made by a press", "not built yet", async (p, check) => {
  await p.goto("/t/443");
  await p.find(".obeya-say.obeya-bot .obeya-msg", "#443");
  const a = await askChange(p, "Change it so the page also says when they asked");
  const text = answerText(a);
  check("the helper names the press and the go-ahead (" + text + ")", /Change the ticket/.test(text) && /ends any earlier go-ahead/.test(text));
  const card = await p.one(".obeya-edit");
  check("the card heads the change as not made yet", !!card && card.querySelector(".obeya-edit-head")?.textContent === "Proposed change to #443 \u00b7 not changed yet");
  check("the line taken out and the line put in", !!card && [...card.querySelectorAll("del.obeya-edit-out")].some((d) => d.textContent === "It works the way it is described here.")
    && [...card.querySelectorAll("ins.obeya-edit-in")].some((d) => d.textContent === "The page also says when they asked."));
  check("the lines that stay fold away", !!card && !!card.querySelector("details.obeya-edit-same summary"));
  check("nothing is written before the press", !p.byText(".obeya-note", "changed #443"));
  await p.press(".obeya-choice", "Change the ticket");
  check("the thread notes it, with no words of it", !!await p.find(".obeya-note", "changed #443's text") && p.byText(".obeya-note", "changed #443's text").textContent.trim() === "@alice changed #443's text");
  // The card is drawn again as its line changes: it is found again.
  check("the card reads Changed, with its presses gone", await p.until(() => { const now = p.all(".obeya-edit").pop(); return !!now && now.querySelector(".obeya-edit-head")?.textContent === "Changed" && !now.querySelector(".obeya-edit-foot")
    && !p.all(".obeya-choice").some((b) => b.textContent === "Change the ticket"); }));
  await p.press(".obeya-topic-open");
  const t = await p.until(() => { const x = p.d.querySelector("#obeya-sheet .obeya-sheet-text"); return x && x.textContent.includes("when they asked") ? x : null; });
  check("the ticket's text has the new line and not the old one", !!t && !t.textContent.includes("It works the way it is described here."));
});

designed("Change it on the change card, and a later proposal replaces it", "not built yet", async (p, check) => {
  await p.goto("/t/443");
  // The box is read after a reload, as in "frozen work says it cannot be paused".
  await p.reload();
  await p.find(".obeya-say.obeya-bot .obeya-msg", "#443");
  await askChange(p, "Change it so the page also says when they asked");
  await p.one(".obeya-edit");
  await p.press(".obeya-edit .obeya-btn", "Change it");
  check("Change it starts a request in the box", await p.until(() => p.d.getElementById("obeya-box").value === "Change the ticket: "));
  p.d.getElementById("obeya-box").value = "";
  await askChange(p, "Change it so the page names who asked first");
  check("a new card is drawn", await p.until(() => p.all(".obeya-edit").length === 2));
  check("the first reads replaced, with no presses", await p.until(() => { const first = p.all(".obeya-edit")[0]; return !!first && first.querySelector(".obeya-edit-head")?.textContent === "Replaced by a later proposal" && !first.querySelector(".obeya-edit-foot"); }));
  check("only the new one can be pressed", p.all(".obeya-choice").filter((b) => b.textContent === "Change the ticket" && !b.disabled).length === 1);
});

designed("a change proposed on text that changed since is refused", "not built yet", async (p, check) => {
  await p.goto("/t/443");
  await p.find(".obeya-say.obeya-bot .obeya-msg", "#443");
  await askChange(p, "Change it so the page also says when they asked");
  await p.one(".obeya-edit");
  const point = "The name should link to their profile";
  await p.say(point);
  await p.reply(point);
  await p.press(".obeya-choice", "Add to the ticket");
  await p.find(".obeya-note", "added a point to #443's text");
  await p.press(".obeya-choice", "Change the ticket");
  const toast = await p.until(() => p.all(".obeya-toast").find((t) => !t.hidden && /changed since this was proposed/.test(t.textContent)));
  check("the press is refused, saying the text changed since", !!toast && /^#443's text changed since this was proposed\. Ask again/.test(toast.textContent.trim()));
  await p.press(".obeya-topic-open");
  const t = await p.until(() => { const x = p.d.querySelector("#obeya-sheet .obeya-sheet-text"); return x && x.textContent.includes("profile") ? x : null; });
  check("the text keeps the point and lacks the change", !!t && !t.textContent.includes("when they asked"));
});

designed("a proposed change cannot be pressed once its ticket is frozen, and says why", "not built yet", async (p, check) => {
  await p.goto("/t/431");
  await p.find(".obeya-say.obeya-bot .obeya-msg", "#431");
  await askChange(p, "Change it so the index also covers comments");
  await p.one(".obeya-edit");
  const go = () => p.all(".obeya-choice").find((b) => b.textContent === "Change the ticket");
  check("while the ticket is paused, the change can be pressed", await p.until(() => { const b = go(); return !!b && !b.disabled && !b.title; }));
  await p.press("#obeya-presses .obeya-btn", "Try again");
  check("once it is built, the press is off", await p.until(() => { const b = go(); return !!b && b.disabled; }));
  check("and says why, as the refusal would", go()?.title === "#431 is frozen while it is being built, so its text stays as it is until that ends.");
  const again = p.byText(".obeya-edit .obeya-btn", "Change it");
  check("Change it on the card can still be pressed", !!again && !again.disabled);
  check("and nothing is written", !p.byText(".obeya-note", "changed #431"));
});

designed("a frozen ticket's text is not changed; the request is kept for later", "not built yet", async (p, check) => {
  await p.goto("/t/428");
  await p.find(".obeya-say.obeya-bot .obeya-msg", "#428");
  const ask = "Change it so the scope step lists what is left out";
  const text = answerText(await askChange(p, ask));
  check("frozen through its epic, it is kept and said so (" + text + ")", text === "Kept. #428 is frozen while its epic is being worked on, so its text stays as it is until that ends. This is answered when that work is done.");
  check("with no Change the ticket and no card", !p.all(".obeya-choice").some((b) => b.textContent === "Change the ticket") && !p.d.querySelector(".obeya-edit"));
  check("the line is marked kept", await p.until(() => { const m = p.all(".obeya-msg.obeya-me").filter((x) => x.textContent.includes("left out")).pop(); return !!m && m.classList.contains("obeya-queued"); }));
  await p.goto("/t/440");
  await p.find(".obeya-say.obeya-bot .obeya-msg", "#440");
  const own = "Change it so the footer is smaller";
  const kept = answerText(await askChange(p, own));
  check("its own work under way: kept, with no card (" + kept + ")", /^Kept\. #440 is being built/.test(kept) && !p.d.querySelector(".obeya-edit")
    && await p.until(() => p.all(".obeya-msg.obeya-me.obeya-queued").some((x) => x.textContent.includes("smaller"))));
});

// ---- The chat's head and the logbook ----

scenario("the chat's head: the title on top, its presses in the corner", async (p, check) => {
  await p.goto("/t/427");
  const open = await p.one("#obeya-topic .obeya-topic-top > h2.obeya-topic-title > .obeya-topic-open");
  check("the title is the press that opens the ticket", !!open && open.title === "Open the ticket" && open.textContent.replace(/\s+/g, " ").trim() === "#427 Wizard keeps answers across a reload");
  check("the ticket's id leads it", !!open && open.querySelector(".obeya-num")?.textContent === "#427");
  check("no View ticket label", !p.d.querySelector("#obeya-topic .obeya-view"));
  const names = p.all("#obeya-topic .obeya-topic-top > .obeya-act").map((b) => b.title).join("|");
  check("Prioritize, pin and remove in the corner, named on hover (" + names + ")", /^Prioritize #427 in Milestones\|(Pin to top|Unpin)\|Remove chat$/.test(names));
  check("the chat's id stays for mentions", !!p.d.querySelector("#obeya-topic .obeya-chat-who"));
  await p.goto("/t/421");
  const epic = await p.one('#obeya-topic .obeya-topic-title > .obeya-topic-open[title="Open the epic"]');
  check("an epic's title wears its marker", !!epic && !!epic.querySelector(".obeya-epic-id") && /Dark mode/.test(epic.textContent));
  check("an epic is not prioritized on its own", !p.d.querySelector("#obeya-topic .obeya-prio"));
});

scenario("the logbook: a filed ticket's issue beside its chat", async (p, check) => {
  await p.goto("/t/427");
  const log = await p.until(() => p.d.querySelector("#obeya-log .obeya-log-tl") && p.d.getElementById("obeya-log"));
  check("the page makes room for it", p.d.querySelector(".obeya-page").classList.contains("obeya-has-log"));
  const h = log && log.querySelector(".obeya-log-head h2");
  check("headed Logbook, with the tracker's mark", !!h && h.textContent.trim() === "Logbook" && !!h.querySelector("svg.obeya-log-mark"));
  const a = log && log.querySelector(".obeya-log-head a.obeya-gh");
  check("a link opens the issue", !!a && a.textContent.trim() === "Open issue #427" && /\/issues\/427$/.test(a.href) && a.target === "_blank");
  check("a press hides it", !!log && !!log.querySelector('.obeya-log-head .obeya-log-hide[aria-label="Hide the logbook"]'));
  const meta = log && log.querySelector(".obeya-log-meta");
  check("the issue's state and who opened it", !!meta && !!meta.querySelector(".obeya-pill") && / opened this/.test(meta.textContent));
  const labels = meta && meta.nextElementSibling;
  check("its labels as chips under that line", !!labels && labels.matches('ul.obeya-log-labels[aria-label="Labels"]') && [...labels.querySelectorAll("li.obeya-log-label")].map((l) => l.textContent).join() === "enhancement");
  check("the issue's text as a document", !!log && /reload/.test(log.querySelector(".obeya-log-text")?.textContent || ""));
  const evs = log ? [...log.querySelectorAll(".obeya-log-tl > .obeya-log-ev")] : [];
  check("its comments in order on a timeline", evs.length === 2 && /Plan agreed/.test(evs[0].textContent) && / commented /.test(evs[1].querySelector(".obeya-log-ev-head").textContent));
  await p.goto("/");
  await p.one(".obeya-hello h1");
  check("a new chat has none", !p.d.querySelector(".obeya-page").classList.contains("obeya-has-log") && !p.d.querySelector("#obeya-log .obeya-log-head"));
  await p.goto("/t/440");
  const chips = await p.until(() => { const l = p.all("#obeya-log .obeya-log-label").map((x) => x.textContent); return l.length ? l : null; });
  check("each label a chip, as the tracker has them", (chips || []).join() === "urgent,search,backend");
});

scenario("the logbook folds into the chat's corner and comes back", async (p, check) => {
  await p.goto("/t/427");
  await p.press("#obeya-log .obeya-log-hide");
  check("put away, the chat has the room", await p.until(() => !p.d.querySelector(".obeya-page").classList.contains("obeya-has-log")));
  const show = await p.one('#obeya-topic .obeya-topic-top > .obeya-log-show[title="Show the logbook"]');
  check("a press with the tracker's mark leads the corner", !!show && !!show.querySelector("svg.obeya-log-mark") && show === p.d.querySelector("#obeya-topic .obeya-topic-top > .obeya-act"));
  check("this browser keeps the choice", p.w.localStorage.getItem("obeya-log-hidden") === "1");
  await p.press("#obeya-topic .obeya-log-show");
  check("brought back", !!await p.until(() => p.d.querySelector(".obeya-page").classList.contains("obeya-has-log") && p.d.querySelector("#obeya-log .obeya-log-head")));
  check("the press leaves the corner", !p.d.querySelector("#obeya-topic .obeya-log-show"));
  check("and this browser forgets the choice", p.w.localStorage.getItem("obeya-log-hidden") === null);
});

scenario("the tracker in a chat keeps the name of the stage the ticket is at", async (p, check) => {
  await p.goto("/t/427");
  const line = await p.one("#obeya-progress .obeya-progress-in.obeya-compact .obeya-line");
  const at = line ? [...line.querySelectorAll(".obeya-sn")].filter((x) => /\bobeya-(now|wait|stop)\b/.test(x.className)) : [];
  check("one stage is where the ticket is, and named", at.length === 1 && !!at[0].querySelector("b").textContent.trim());
  check("the others are there to be hidden when narrow", !!line && line.querySelectorAll(".obeya-sn").length === 6);
  // The first stage is Idea (D22), never Prototype.
  const names = line ? [...line.querySelectorAll(".obeya-sn b")].map((b) => b.textContent.replace(/, paused$/, "")) : [];
  check("the line starts at Idea, with no Prototype stage", names.join("|") === "Idea|In line|Blueprint|Production|Review|Shipped");
});

scenario("a ticket not in line yet is at Idea", async (p, check) => {
  await p.goto("/t/425");
  const line = await p.one("#obeya-progress .obeya-progress-in.obeya-compact .obeya-line");
  const at = line ? [...line.querySelectorAll(".obeya-sn")].filter((x) => /\bobeya-(now|wait|stop)\b/.test(x.className)) : [];
  check("its current stage is the first, Idea, now", at.length === 1 && at[0] === line.firstElementChild
    && /\bobeya-idea\b/.test(at[0].className) && /\bobeya-now\b/.test(at[0].className) && at[0].querySelector("b").textContent === "Idea");
  check("nothing after it is ticked", !!line && [...line.querySelectorAll(".obeya-sn")].slice(1).every((x) => /\bobeya-todo\b/.test(x.className)));
});

// One wait for the sample news serves both: it moves #427 to ready to merge
// with no preview, and #440, whose preview is up.
designed("the news: comments wait for the work, and a ticket ready to merge says to try it", "not built yet", async (p, check) => {
  await p.press("#obeya-tasks-btn");
  await p.press("#obeya-mega .obeya-mega-row", "#440");
  await p.until(() => /#440/.test(p.d.getElementById("obeya-topic").textContent) && !p.d.querySelector("#obeya-stream .obeya-skel-wrap"));
  await p.say("Please keep the footer small");
  check("kept for later", !!await p.one(".obeya-msg.obeya-me.obeya-queued"));
  const keptSaid = answerText(await p.reply("Please keep the footer small"));
  check("answered at once: kept, and it cannot be paused", /^Kept\. #440 is being built/.test(keptSaid) && /cannot be paused/.test(keptSaid));
  check("no answer to it yet", !p.byText(".obeya-say.obeya-bot .obeya-msg", "What you asked while it was frozen"));
  p.d.getElementById("obeya-newchat").click();
  const row = (title) => p.byText("#obeya-chats .obeya-row", title);
  const unread = (title) => !!row(title)?.classList.contains("obeya-unread");
  // The sample news moves #427 on after about 8 seconds, which brings its
  // chat to the top, and #440 after about 36, which brings this one back.
  // The deadline is the news's own moment for #440, and the usual time for a state to show after it.
  await p.until(() => p.all("#obeya-chats .obeya-row")[0] === row("Footer overlaps the chat on phones") && unread("Footer overlaps") && unread("Wizard keeps answers"), newsAt(440, "review") + DEADLINE);
  check("the chat about a ticket ready to merge comes to the top", p.all("#obeya-chats .obeya-row")[0] === row("Footer overlaps the chat on phones"));
  check("both chats are marked unread", unread("Footer overlaps") && unread("Wizard keeps answers"));
  row("Footer overlaps").click();
  check("answered when the work is done", !!await p.find(".obeya-say.obeya-bot .obeya-msg", "What you asked while it was frozen"));
  const ready = await p.find(".obeya-say.obeya-bot .obeya-msg p", "#440 is ready to merge");
  const link = ready && ready.querySelector("a.obeya-try");
  check("with its preview up, the line says to try it", !!ready && ready.textContent === "#440 is ready to merge. Try it: uat-470.acme.tehas");
  check("the link is the preview, named by its host", !!link && link.getAttribute("href") === "https://uat-470.acme.tehas/" && link.textContent === "uat-470.acme.tehas");
  const pr = await p.find("#obeya-presses a.obeya-btn", "Open the pull request");
  const tryIt = p.d.querySelector("#obeya-presses .obeya-try");
  check("its actions offer Open preview beside the pull request", !!tryIt && !!pr && tryIt.tagName === "BUTTON" && tryIt.textContent === "Open preview" && tryIt.parentElement === pr.parentElement);
  // A plain press on the line's link opens the preview here; a modified one
  // is left to the browser, which opens a tab.
  let kept = null;
  p.w.addEventListener("click", (e) => { if (e.target === link) { kept = !e.defaultPrevented; e.preventDefault(); } });
  link.dispatchEvent(new p.w.MouseEvent("click", { bubbles: true, cancelable: true, ctrlKey: true }));
  check("a modified press on the link is the browser's", kept === true && !p.d.querySelector("dialog.obeya-preview[open]"));
  link.dispatchEvent(new p.w.MouseEvent("click", { bubbles: true, cancelable: true }));
  const pv = await p.one("dialog.obeya-preview[open]");
  check("a plain press on it opens the preview", kept === false && !!pv && pv.querySelector("iframe")?.getAttribute("src") === "https://uat-470.acme.tehas/");
  pv?.querySelector(".obeya-close").click();
  check("which closes", await p.until(() => !p.d.querySelector("dialog.obeya-preview[open]")));
  row("Wizard keeps answers").click();
  const bare = await p.find(".obeya-say.obeya-bot .obeya-msg p", "#427 is ready to merge");
  check("with no preview, the line has no link", !!bare && bare.textContent === "#427 is ready to merge." && !bare.querySelector("a"));
  await p.until(() => /#427/.test(p.d.getElementById("obeya-topic").textContent) && p.byText("#obeya-presses a.obeya-btn", "Open the pull request"));
  check("and its actions have no preview", !!p.byText("#obeya-presses a.obeya-btn", "Open the pull request") && !p.d.querySelector("#obeya-presses .obeya-try"));
  const said = p.d.getElementById("obeya-stream").textContent + (ready ? ready.textContent : "");
  check("no word of UAT or preview", !/\bUAT\b/.test(said) && !/preview/i.test(said));
});

designed("a ticket ready to merge opens its preview in a dialog", "not built yet", async (p, check) => {
  await p.goto("/t/424");
  await p.press("#obeya-presses .obeya-btn", "Open preview");
  const pv = await p.one("dialog.obeya-preview[open]");
  const h = pv && pv.querySelector(".obeya-sheet-head");
  check("titled by the ticket, with the preview's host", !!h && h.querySelector("h2")?.textContent === "Preview of #424" && h.querySelector(".obeya-sheet-meta")?.textContent === "uat-454.acme.tehas"
    && pv.getAttribute("aria-labelledby") === h.querySelector("h2").id);
  const f = pv && pv.querySelector(".obeya-pv-stage > iframe.obeya-pv-frame");
  const sandbox = (f?.getAttribute("sandbox") || "").split(/\s+/);
  check("the app in a frame drawn at a desktop's size", !!f && f.getAttribute("src") === "https://uat-454.acme.tehas/" && f.getAttribute("width") === "1440" && f.getAttribute("height") === "900" && f.title === "Preview of uat-454.acme.tehas");
  check("sandboxed, sending no referrer, and never taking over the page", sandbox.includes("allow-scripts") && !sandbox.some((x) => /top-navigation/.test(x)) && f?.getAttribute("referrerpolicy") === "no-referrer");
  const full = pv && p.byText("dialog.obeya-preview a.obeya-btn", "Open in a full window");
  check("with a way to open it in a window of its own", !!full && full.getAttribute("href") === "https://uat-454.acme.tehas/" && full.target === "_blank" && /noopener/.test(full.rel));
  pv?.querySelector(".obeya-close").click();
  check("× closes it, and the chat is as it was", await p.until(() => !p.d.querySelector("dialog.obeya-preview[open]") && p.route() === "/t/424"));
  await p.press(".obeya-topic-open");
  await p.press("#obeya-sheet .obeya-sheet-pin .obeya-btn", "Open preview");
  check("the ticket view offers it too", !!await p.one("dialog.obeya-preview[open]") && p.d.querySelector("dialog.obeya-preview h2")?.textContent === "Preview of #424");
});

// #440 is being built, and its pull request's preview is up (D40).
designed("a ticket's preview is offered at any stage while it serves", "not built yet", async (p, check) => {
  await p.goto("/t/440");
  const open = await p.find("#obeya-presses .obeya-btn", "Open preview");
  check("a ticket not yet ready to merge offers Open preview", !!open && open.tagName === "BUTTON" && !p.byText("#obeya-presses a.obeya-btn", "Open the pull request"));
  open.click();
  const pv = await p.one("dialog.obeya-preview[open]");
  check("it opens in the dialog", !!pv && pv.querySelector("iframe")?.getAttribute("src") === "https://uat-470.acme.tehas/" && pv.querySelector("h2")?.textContent === "Preview of #440");
  const full = pv && p.byText("dialog.obeya-preview a.obeya-btn", "Open in a full window");
  check("with a plain link to a full window", !!full && full.getAttribute("href") === "https://uat-470.acme.tehas/" && full.target === "_blank");
  pv?.querySelector(".obeya-close").click();
  await p.until(() => !p.d.querySelector("dialog.obeya-preview[open]"));
  check("the logbook shows it too", !!await p.one('#obeya-log section.obeya-log-pv[aria-label="Preview of #440"]'));
  await p.goto("/t/427");
  await p.find("#obeya-presses .obeya-btn", "Hold");
  check("a ticket with no preview offers none", !p.d.querySelector("#obeya-presses .obeya-try") && !p.d.querySelector("#obeya-log section.obeya-log-pv"));
});

scenario("a ticket ready to merge shows its preview at the foot of the logbook", async (p, check) => {
  await p.goto("/t/424");
  const pv = await p.one('#obeya-log section.obeya-log-pv[aria-label="Preview of #424"]');
  check("under the logbook's text and comments", !!pv && pv === p.d.getElementById("obeya-log").lastElementChild && !!pv.previousElementSibling?.matches(".obeya-log-body"));
  const head = pv && pv.querySelector(".obeya-log-pv-head");
  check("headed Preview", head?.querySelector("h3")?.textContent === "Preview");
  // The heading folds the picture up and unfolds it down (D42).
  const fold = head && head.querySelector("h3 > button.obeya-log-pv-fold"), body = pv && pv.querySelector(".obeya-log-pv-body");
  check("the heading is a press that says the picture is open", !!fold && fold.getAttribute("aria-expanded") === "true" && fold.getAttribute("aria-controls") === body?.id && !pv.classList.contains("obeya-folded"));
  fold?.click();
  check("pressed, the picture and its address fold away and take no press", fold?.getAttribute("aria-expanded") === "false" && pv.classList.contains("obeya-folded") && !!body && body.hasAttribute("inert"));
  check("Enlarge stays in the head row", !!head && !!p.byText(".obeya-log-pv-head button.obeya-log-pv-big", "Enlarge"));
  check("this browser keeps the choice", p.w.localStorage.getItem("obeya-preview-folded") === "1");
  fold?.click();
  check("pressed again, it unfolds, and the browser forgets the choice", fold?.getAttribute("aria-expanded") === "true" && !pv.classList.contains("obeya-folded") && !body.hasAttribute("inert") && p.w.localStorage.getItem("obeya-preview-folded") === null);
  // The thumbnail is a picture, and the dialog is where the app is used (D42).
  check("the way to a full window is in the dialog, not here", !!pv && !pv.querySelector("a"));
  const said = pv && pv.querySelector("p.obeya-log-pv-url");
  check("the preview's address is under the picture, as text", !!said && said.textContent === "https://uat-454.acme.tehas/" && !!said.previousElementSibling?.matches(".obeya-log-pv-wrap"));
  const f = await p.one("#obeya-log .obeya-log-pv .obeya-pv-stage.obeya-log-pv-stage > iframe.obeya-pv-frame");
  const sandbox = (f?.getAttribute("sandbox") || "").split(/\s+/);
  check("the app drawn at a desktop's size, scaled to the column", !!f && f.getAttribute("src") === "https://uat-454.acme.tehas/" && f.getAttribute("width") === "1440" && f.getAttribute("height") === "900"
    && f.title === "Preview of uat-454.acme.tehas" && f.getAttribute("loading") === "lazy");
  check("sandboxed as the dialog's is", sandbox.includes("allow-scripts") && !sandbox.some((x) => /top-navigation/.test(x)) && f?.getAttribute("referrerpolicy") === "no-referrer");
  check("locked: nothing in it takes a press, a key or the focus", !!f && f.hasAttribute("inert") && f.tabIndex === -1 && f.getAttribute("aria-hidden") === "true");
  const over = pv && pv.querySelector(".obeya-log-pv-wrap > button.obeya-log-pv-over");
  check("a button over the picture is named for what it does", !!over && over.getAttribute("aria-label") === "Enlarge the preview of #424" && over.type === "button" && over.previousElementSibling?.matches(".obeya-log-pv-stage"));
  over?.click();
  const first = await p.one("dialog.obeya-preview[open]");
  const inDlg = first && first.querySelector(".obeya-pv-stage > iframe.obeya-pv-frame");
  check("a press on the picture opens the dialog, where the app can be used", !!first && first.querySelector("h2")?.textContent === "Preview of #424" && !!inDlg && !inDlg.hasAttribute("inert")
    && !!p.byText("dialog.obeya-preview a.obeya-btn", "Open in a full window"));
  first?.querySelector(".obeya-close").click();
  await p.until(() => !p.d.querySelector("dialog.obeya-preview[open]"));
  const big = head && [...head.querySelectorAll("button.obeya-log-pv-big")].find((b) => b.textContent === "Enlarge");
  big?.click();
  const dlg = await p.one("dialog.obeya-preview[open]");
  check("Enlarge opens the preview's dialog", !!big && !!dlg && dlg.querySelector("h2")?.textContent === "Preview of #424");
  dlg?.querySelector(".obeya-close").click();
  await p.until(() => !p.d.querySelector("dialog.obeya-preview[open]"));
  await p.goto("/t/427");
  await p.until(() => p.d.querySelector("#obeya-log .obeya-log-body"));
  check("a ticket not ready to merge has none", !p.d.querySelector("#obeya-log .obeya-log-pv"));
});

// ---- Releases ----

scenario("the board: auto release and epics as one", async (p, check) => {
  check("milestones names the current release", await p.until(() => /Current 0\.8/.test(p.d.getElementById("obeya-milestones").textContent)));
  check("and no live one", !/Live/.test(p.d.getElementById("obeya-milestones").textContent + p.d.getElementById("obeya-milestones").title));
  p.d.getElementById("obeya-milestones").click();
  await p.press("#obeya-mega .obeya-btn", "Open the Milestones view");
  const cols = () => p.all("#obeya-sheet .obeya-board-col");
  check("three columns: current, next, backlog", await p.until(() => cols().length === 3 && cols().map((c) => c.querySelector(".obeya-ms-when")?.textContent).join() === "current,next,backlog"));
  check("current is the latest release, and takes patches", /^0\.8 /.test(cols()[0].querySelector("h3").textContent) && /which takes patches/.test(p.d.getElementById("obeya-sheet").textContent));
  check("epics framed as one", p.all("#obeya-sheet .obeya-board-group").length > 0);
  const cards = (c) => [...c.querySelectorAll(".obeya-board-card")].map((x) => x.textContent.match(/#\d+/)?.[0]).join();
  const patch = cards(cols()[0]);
  await p.press("#obeya-sheet .obeya-btn.obeya-auto");
  check("a plan is proposed, nothing saved", !!await p.find("#obeya-sheet .obeya-plan-banner", "Nothing is saved until you apply"));
  check("it fills the next release, with no waves", !/wave/i.test(p.d.querySelector("#obeya-sheet .obeya-plan-banner").textContent) && /into the next release/.test(p.d.querySelector("#obeya-sheet .obeya-plan-banner").textContent));
  check("the current release stays as it is", cards(cols()[0]) === patch && !cols()[0].querySelector(".obeya-bc-from"));
  const open = cols()[1].querySelectorAll(".obeya-board-card:not(.obeya-done)").length;
  check("next takes at most ten", open <= 10);
  await p.press("#obeya-sheet .obeya-btn", "Apply plan");
  check("applied and saved", await p.until(() => !!p.byText("#obeya-board-save", "saved") || !!p.byText("#obeya-board-save", "Saving")));
  check("ready to merge shows almost done", !!await p.one("#obeya-sheet .obeya-board-card.obeya-almost, #obeya-sheet .obeya-board-card.obeya-done"));
});

// The board's parts, and a pointer's presses and drags on them. jsdom has
// no layout and no pointer events: a press is a mouse event of the
// pointer's type with a pointer id, and what lies under a point is the list
// `under` names.
const cols = (p) => p.all("#obeya-sheet .obeya-board-col");
const col = (p, slot) => cols(p).find((c) => c.querySelector(".obeya-ms-when")?.textContent === slot);
const cardOf = (p, n) => p.d.querySelector('#obeya-sheet .obeya-board-card[data-obeya-n="' + n + '"]');
const foldOf = (p, n) => p.d.querySelector('#obeya-sheet details.obeya-bg[data-obeya-epic="' + n + '"]');
const slotOf = (p, n) => cardOf(p, n)?.closest(".obeya-board-col")?.querySelector(".obeya-ms-when")?.textContent;
const inCol = (p, slot, n) => !!col(p, slot)?.querySelector('.obeya-board-card[data-obeya-n="' + n + '"]');
async function openBoard(p) {
  p.d.getElementById("obeya-milestones").click();
  await p.press("#obeya-mega .obeya-btn", "Open the Milestones view");
  return p.until(() => cols(p).length === 3 && p.all("#obeya-sheet .obeya-board-card").length > 5 && p.d.getElementById("obeya-sheet").open);
}
const pointer = (p, node, type, x = 10, y = 10, id = 1, o = {}) => {
  const e = new p.w.MouseEvent(type, { bubbles: true, cancelable: true, button: 0, buttons: o.buttons ?? (type === "pointerup" ? 0 : 1), clientX: x, clientY: y });
  Object.defineProperty(e, "pointerId", { value: id });
  if (o.kind) Object.defineProperty(e, "pointerType", { value: o.kind });
  return node.dispatchEvent(e);
};
/** Makes `list` what lies under every point, as the browser's hit test would say. */
const under = (p, list) => { p.d.elementFromPoint = () => list; };
/** The next task: a browser sends each pointer event in a task of its own. */
const task = () => new Promise((r) => setTimeout(r, 0));
/**
 * Once the page's hold has had its time: HOLD from now. The page set its
 * timer of HOLD at the press, before this one, so it fires first however
 * slow the machine. For a check that a hold did not lift.
 */
const pastHold = (p) => p.wait(HOLD);
/**
 * Whether `node` has lifted once its hold is over. `end` is made with the
 * press, before any wait: HOLD from then, just after the page's own hold
 * timer, set first and as long, which fires first however slow the
 * machine. A card that lifts on time has lifted by then; one whose hold
 * started again on a move, or never ends, has not.
 */
const lifts = async (p, node, end = p.wait(HOLD)) => {
  await end;
  return node.classList.contains("obeya-armed");
};
/**
 * Moments in a hold, as fractions of HOLD from now: made with the press,
 * each comes in its place in the hold, before the hold's own timer, however
 * slow the machine, since timers fire in the order they are due.
 */
const inHold = (...at) => at.map((f) => new Promise((r) => setTimeout(r, HOLD * f)));
/**
 * Presses `node` at `from` while the hand wanders by a few pixels, then
 * moves over `list` and lets go there, each event in a task of its own as
 * a browser sends them. Held, the wandering is spread over the hold and the
 * card must have lifted when the hold is over; quick, the press wanders
 * for a sixth of the hold and moves off after a fifth, a real press that is
 * still too short. Every moment is set with the press, on the page's clock.
 * Says whether it lifted.
 */
async function holdAndDrop(p, node, list, held = true, from = node.querySelector(".obeya-bc-rank, summary b")) {
  under(p, list);
  pointer(p, from, "pointerdown", 10, 10);
  const end = held ? p.wait(HOLD) : null;
  const wander = held ? inHold(0.15, 0.3, 0.45, 0.6, 0.75) : inHold(0.03, 0.06, 0.09, 0.12, 0.15);
  const off = held ? [] : inHold(0.2, 0.21, 0.22, 0.23);
  for (const [i, [dx, dy]] of [[3, 2], [7, -2], [2, 5], [8, 4], [-3, 6]].entries()) { await wander[i]; pointer(p, from, "pointermove", 10 + dx, 10 + dy); }
  let lifted;
  if (held) {
    lifted = await lifts(p, node, end);
    for (const [x, y] of [[60, 120], [200, 400]]) { await task(); pointer(p, node, "pointermove", x, y); }
    await task();
  } else {
    await off[0];
    lifted = node.classList.contains("obeya-armed");
    for (const [i, [x, y]] of [[60, 120], [200, 400]].entries()) { await off[i + 1]; pointer(p, node, "pointermove", x, y); }
    await off[3];
  }
  pointer(p, node, "pointerup", 200, 400);
  return lifted;
}
/**
 * Lays each part of a list out 70 px high, from 100 px down, as a browser
 * would, so a drop can land before a unit and not only at the end.
 */
function laid(p) {
  const H = p.w.HTMLElement.prototype, rect = H.getBoundingClientRect;
  const spot = (e) => !!e.parentElement?.classList.contains("obeya-board-list");
  H.getBoundingClientRect = function () {
    if (!spot(this)) return rect.call(this);
    const t = 100 + 70 * [...this.parentElement.children].indexOf(this);
    return { top: t, bottom: t + 70, left: 0, right: 300, width: 300, height: 70, x: 0, y: t };
  };
  Object.defineProperty(H, "offsetHeight", { configurable: true, get() { return spot(this) ? 70 : 0; } });
}
/** The top of the unit that holds ticket `n`, as laid out. */
const topOf = (p, n) => { const c = cardOf(p, n); return (c.closest(".obeya-board-group") || c).getBoundingClientRect().top; };
/** The open tickets of a column, in order. */
const orderOf = (p, slot) => [...col(p, slot).querySelectorAll(".obeya-board-card:not(.obeya-done)")].map((c) => c.dataset.obeyaN).join(" ");
/** Whether a toast says anything of ticket `n`. */
const toasted = (p, n) => p.all(".obeya-toast").some((t) => !t.hidden && t.textContent.includes("#" + n + " "));
/** Holds ticket `n` by its rank until it lifts, then moves to `y`. */
async function lift(p, n, y) {
  const c = cardOf(p, n);
  pointer(p, c.querySelector(".obeya-bc-rank"), "pointerdown", 10, 10);
  const up = await lifts(p, c);
  pointer(p, c, "pointermove", 200, y);
  return up;
}
// Columns as tall as their contents, in a board 1000 px high: a card 70 px,
// an epic's head 40, anything else 30. Next fits; the backlog does not.
function tall(p) {
  const H = p.w.HTMLElement.prototype, list = (e) => e.classList.contains("obeya-board-list");
  const high = (e) => [...e.children].reduce((h, c) => h + (c.matches(".obeya-board-group")
    ? 40 + (c.querySelector("details")?.open === false ? 0 : 70 * c.querySelectorAll(".obeya-board-card").length)
    : c.matches(".obeya-board-card:not(.obeya-done)") ? 70 : 30), 0);
  Object.defineProperty(H, "scrollHeight", { configurable: true, get() { return list(this) ? high(this) : 0; } });
  Object.defineProperty(H, "clientHeight", { configurable: true, get() { return list(this) ? 1000 : 0; } });
}

designed("prioritize opens Milestones at the ticket", "not built yet", async (p, check) => {
  await p.goto("/t/452");
  tall(p);
  const seen = { scrolled: null, wiggled: null };
  p.w.Element.prototype.scrollIntoView = function (o) { seen.scrolled = [this, o]; };
  const animate = p.w.Element.prototype.animate;
  p.w.Element.prototype.animate = function (k, o) { if (o && o.iterations === 2) seen.wiggled = this; return animate.call(this, k, o); };
  const prio = await p.find("#obeya-presses .obeya-btn", "Prioritize");
  check("a ticket in a release has Prioritize in its actions", !!prio);
  await p.press("#obeya-presses .obeya-btn", "Prioritize");
  check("the whole Milestones view opens, with its address", await p.until(() => p.route() === "/t/452?view=milestones" && cols(p).length === 3));
  const card = await p.until(() => cardOf(p, 452)?.classList.contains("obeya-found") && cardOf(p, 452));
  check("the ticket's card is outlined", !!card);
  check("its folded epic is opened", foldOf(p, 449)?.open === true);
  check("the other epics of its column stay folded", foldOf(p, 436)?.open === false);
  // The board may be drawn again meanwhile, so the card is named by its number.
  check("the card is scrolled to the middle of its column", seen.scrolled?.[0]?.dataset.obeyaN === "452" && seen.scrolled?.[1]?.block === "center");
  check("its title has focus", await p.until(() => p.d.activeElement === cardOf(p, 452)?.querySelector(".obeya-bc-title")));
  check("it wiggles twice", await p.until(() => seen.wiggled?.dataset.obeyaN === "452"));
  check("the outline goes after a moment", await p.until(() => cardOf(p, 452) && !cardOf(p, 452).classList.contains("obeya-found")));
  p.back();
  check("back returns to the ticket's chat", await p.until(() => p.route() === "/t/452" && !p.d.getElementById("obeya-sheet").open && !!p.byText("#obeya-presses .obeya-btn", "Prioritize")));
});

designed("back and forward go through Milestones and lists", "not built yet", async (p, check) => {
  const sheet = () => p.d.getElementById("obeya-sheet"), list = () => p.d.getElementById("obeya-list");
  await p.drawn();
  await openBoard(p);
  check("the board has its address", p.route() === "/?view=milestones");
  (await p.until(() => cardOf(p, 455)?.querySelector(".obeya-bc-title"))).click();
  check("a card opens its ticket's chat", await p.until(() => p.route() === "/t/455" && !sheet().open));
  p.back();
  check("back returns to the board", await p.until(() => p.route() === "/?view=milestones" && sheet().open && !!cardOf(p, 455)));
  p.forward();
  check("forward opens the ticket's chat again", await p.until(() => p.route() === "/t/455" && !sheet().open));
  await openBoard(p);
  await p.until(() => p.route() === "/t/455?view=milestones");
  await p.press("#obeya-sheet .obeya-btn", "Done");
  check("Done takes the board out of the address", await p.until(() => p.route() === "/t/455" && !sheet().open));
  await traverse(p, p.back);
  check("so back does not open it again", p.route() === "/t/455" && !sheet().open);
  await traverse(p, p.forward);
  p.d.getElementById("obeya-pins-btn").click();
  await p.press("#obeya-mega .obeya-btn", "View all chats");
  const at = await p.until(() => list().open && p.route().startsWith("/t/455?list=chats") && p.all("#obeya-list-body tbody tr").length > 0 && p.route());
  check("a list opened", !!at);
  p.all("#obeya-list-body tbody tr").find((r) => r.getAttribute("aria-current") !== "true").click();
  const to = await p.until(() => !list().open && !/list=/.test(p.route()) && p.route() !== "/t/455" && p.route());
  check("a row opens its chat", !!to);
  p.back();
  check("back returns to the list", await p.until(() => list().open && p.route() === at));
  p.forward();
  check("forward opens the chat again", await p.until(() => !list().open && p.route() === to));
});

scenario("epics fold on the board, and the person's choice holds", async (p, check) => {
  await p.drawn();
  tall(p);
  await openBoard(p);
  const folds = (slot) => [...(col(p, slot)?.querySelectorAll("details.obeya-bg") || [])];
  check("each epic is a details whose head is its summary", folds("next").length === 3 && folds("next").every((d) => d.firstElementChild?.matches("summary.obeya-bg-head")));
  check("a column whose tickets fit shows its epics open", await p.until(() => folds("next").every((d) => d.open)));
  check("one that needs scrolling starts with them folded", await p.until(() => folds("backlog").length === 6 && folds("backlog").every((d) => !d.open)));
  const head = foldOf(p, 436).querySelector("summary");
  check("the head has the epic's id, title and that it ships as one", /#436/.test(head.textContent) && /Weekly report by email/.test(head.textContent) && /ships as one/.test(head.textContent));
  check("and how many tickets it folds", head.querySelector(".obeya-bg-count")?.textContent === "2 tickets");
  // The choice is kept as each details says it toggled, a task after the press.
  const toggled = [436, 415].map((n) => { const d = foldOf(p, n), was = { heard: false }; d.addEventListener("toggle", () => { was.heard = true; }, { once: true }); return was; });
  head.click();
  foldOf(p, 415).querySelector("summary").click();
  check("a press on the head opens or folds it", foldOf(p, 436).open && !foldOf(p, 415).open);
  await p.until(() => toggled.every((t) => t.heard));
  await p.press("#obeya-sheet .obeya-btn", "Done");
  await p.until(() => !p.d.getElementById("obeya-sheet").open);
  await openBoard(p);
  check("the person's choice holds", await p.until(() => foldOf(p, 436)?.open === true && foldOf(p, 415)?.open === false && foldOf(p, 412)?.open === true && foldOf(p, 447)?.open === false));
});

scenario("a card or an epic drags only after a held press", async (p, check) => {
  await p.drawn();
  await openBoard(p);
  const list = (slot) => col(p, slot).querySelector(".obeya-board-list");
  // Held for a second, a card arms, though the hand wanders a little; moved
  // further or let go before that, it does not.
  const held = cardOf(p, 456), moved = cardOf(p, 457), home = slotOf(p, 456);
  pointer(p, held.querySelector(".obeya-bc-title"), "pointerdown", 10, 10, 1);
  pointer(p, moved.querySelector(".obeya-bc-rank"), "pointerdown", 10, 10, 2);
  pointer(p, moved.querySelector(".obeya-bc-rank"), "pointermove", 30, 10, 2);
  const end = p.wait(HOLD), [wandered] = inHold(0.3);
  check("a held card wiggles first", held.classList.contains("obeya-holding") && !held.classList.contains("obeya-armed"));
  await wandered;
  pointer(p, held.querySelector(".obeya-bc-title"), "pointermove", 16, 14, 1);
  check("a hand that wanders a few pixels still holds", held.classList.contains("obeya-holding"));
  await lifts(p, held, end);
  check("then it lifts", held.classList.contains("obeya-armed") && !held.classList.contains("obeya-holding"));
  check("a press that moved does not arm", !moved.classList.contains("obeya-armed") && !moved.classList.contains("obeya-holding"));
  check("nothing on the board drags the browser's way", !p.d.querySelector("#obeya-sheet [draggable=\"true\"]"));
  pointer(p, held.querySelector(".obeya-bc-title"), "pointerup", 16, 14, 1);
  held.querySelector(".obeya-bc-title").click();
  await p.wait(300);
  check("a completed hold is not also a click", p.d.getElementById("obeya-sheet").open && p.route() === "/?view=milestones");
  check("let go where it was, it stays", home !== "next" && slotOf(p, 456) === home && !held.classList.contains("obeya-armed"));
  // A quick drag does not move.
  check("a quick drag does not lift", !await holdAndDrop(p, cardOf(p, 455), list("next"), false));
  await p.quiet();
  await p.wait(300);
  check("and nothing moves", inCol(p, "backlog", 455) && !inCol(p, "next", 455));
  // Held, with the hand wandering a few pixels, a card follows the pointer and lands where it is let go.
  const card = cardOf(p, 455), target = list("next");
  under(p, target);
  pointer(p, card.querySelector(".obeya-bc-rank"), "pointerdown", 10, 10);
  const cardEnd = p.wait(HOLD), wander = inHold(0.15, 0.3, 0.45, 0.6);
  for (const [i, [dx, dy]] of [[3, 2], [7, -2], [2, 5], [8, 4]].entries()) { await wander[i]; pointer(p, card.querySelector(".obeya-bc-rank"), "pointermove", 10 + dx, 10 + dy); }
  await lifts(p, card, cardEnd);
  check("a held card lifts though the hand wandered", card.classList.contains("obeya-armed"));
  pointer(p, card, "pointermove", 200, 400);
  check("then a light copy of it follows the pointer", !!p.d.querySelector("#obeya-sheet .obeya-ghost[data-obeya-n=\"455\"]") && card.classList.contains("obeya-dragging"));
  check("and the board shows where it would land", target.classList.contains("obeya-drop-end"));
  pointer(p, card, "pointerup", 200, 400);
  check("let go, the copy goes", !p.d.querySelector("#obeya-sheet .obeya-ghost") && !p.d.querySelector("#obeya-sheet .obeya-drop-end, #obeya-sheet .obeya-drop-before"));
  check("and the card moves", await p.until(() => inCol(p, "next", 455) && !inCol(p, "backlog", 455)));
  // Escape puts a lifted card back.
  await p.quiet();
  const back = cardOf(p, 456);
  under(p, list("next"));
  pointer(p, back.querySelector(".obeya-bc-rank"), "pointerdown", 10, 10);
  await lifts(p, back);
  pointer(p, back, "pointermove", 200, 400);
  check("a lifted card can be put back", back.classList.contains("obeya-armed") && list("next").classList.contains("obeya-drop-end"));
  p.d.dispatchEvent(new p.w.KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }));
  check("Escape puts it back", !back.classList.contains("obeya-armed") && !p.d.querySelector("#obeya-sheet .obeya-ghost, #obeya-sheet .obeya-drop-end"));
  pointer(p, back, "pointerup", 200, 400);
  await p.wait(300);
  check("without closing the board or moving it", p.d.getElementById("obeya-sheet").open && slotOf(p, 456) === home);
  // Held by its head, the whole epic lifts, and moves as one.
  await p.quiet();
  const g = await p.until(() => foldOf(p, 436)?.closest(".obeya-board-group"));
  check("an epic held by its head lifts", await holdAndDrop(p, g, list("next"), true, g.querySelector("summary b")));
  check("and moves with all its tickets", await p.until(() => inCol(p, "next", 437) && inCol(p, "next", 451) && !inCol(p, "backlog", 437)));
});

scenario("a drag lands before a unit, in its own column or another, and let go in place it moves nothing", async (p, check) => {
  await p.drawn();
  await openBoard(p);
  laid(p);
  const list = (slot) => col(p, slot).querySelector(".obeya-board-list");
  const was = orderOf(p, "backlog");
  // Let go where it is, just below its own middle: no move and no word of one.
  under(p, list("backlog"));
  check("a held card lifts", await lift(p, 456, topOf(p, 456) + 10));
  check("the drop line is never on the lifted card", !cardOf(p, 456).classList.contains("obeya-drop-before") && cardOf(p, 457).classList.contains("obeya-drop-before"));
  pointer(p, cardOf(p, 456), "pointerup", 200, topOf(p, 456) + 10);
  await p.wait(500);
  await p.quiet();
  check("let go in place, nothing moves", orderOf(p, "backlog") === was);
  check("and nothing says it did", !toasted(p, 456) && !p.byText("#obeya-board-save", "Saving") && !p.byText("#obeya-board-save", "All changes saved"));
  // Before a unit higher in its own column.
  check("a card lifts again", await lift(p, 456, topOf(p, 455) + 10));
  check("the drop line shows above the unit", cardOf(p, 455).classList.contains("obeya-drop-before"));
  pointer(p, cardOf(p, 456), "pointerup", 200, topOf(p, 455) + 10);
  check("it lands before that unit", await p.until(() => / 456 455 457$/.test(orderOf(p, "backlog"))));
  // Before a unit of another column.
  await p.quiet();
  under(p, list("next"));
  check("a card lifts once more", await lift(p, 457, topOf(p, 424) + 10));
  pointer(p, cardOf(p, 457), "pointerup", 200, topOf(p, 424) + 10);
  check("it lands in the other column, before that unit", await p.until(() => / 457 424$/.test(orderOf(p, "next")) && !inCol(p, "backlog", 457)));
});

scenario("a note said while the board is open lies over it", async (p, check) => {
  await p.drawn();
  // The window has no popover: this one keeps what is shown, the last on top.
  const shown = [], proto = p.w.HTMLElement.prototype, matches = proto.matches;
  const hide = (el) => { if (shown.includes(el)) shown.splice(shown.indexOf(el), 1); };
  proto.showPopover = function () { shown.push(this); };
  proto.hidePopover = function () { hide(this); };
  proto.matches = function (s) { return s === ":popover-open" ? shown.includes(this) : matches.call(this, s); };
  await openBoard(p);
  shown.push(p.d.getElementById("obeya-sheet"));
  (await p.until(() => p.d.querySelector('#obeya-sheet [aria-label="Move #435 up"]:not([disabled])'))).click();
  const toast = await p.until(() => p.all(".obeya-toast").find((t) => !t.hidden && t.textContent.includes("#435")));
  check("the note says what came of the press", !!toast);
  check("and it was shown after the board, so over it", shown.at(-1) === toast);
});

scenario("a new drawing of the board ends a hold or a drag, and moves nothing", async (p, check) => {
  await p.drawn();
  await openBoard(p);
  const list = (slot) => col(p, slot).querySelector(".obeya-board-list");
  // An arrow on another card moves it, and the board is drawn again.
  const redraw = async (held) => { (await p.until(() => p.d.querySelector('#obeya-sheet [aria-label="Move #435 up"]:not([disabled])'))).click(); return p.until(() => !held.isConnected); };
  under(p, list("next"));
  // Drawn again while held: it never lifts.
  const held = cardOf(p, 456);
  pointer(p, held.querySelector(".obeya-bc-rank"), "pointerdown", 10, 10);
  await task();
  check("drawn again during the hold", await redraw(held) && held.classList.contains("obeya-holding") === false);
  check("the hold ended with it", !p.d.querySelector("#obeya-sheet .obeya-holding, #obeya-sheet .obeya-armed"));
  under(p, list("next"));
  await pastHold(p);
  await p.quiet();
  // A browser sends the pointer's events to what is under it now.
  pointer(p, cardOf(p, 456), "pointermove", 200, 400);
  check("nothing lifts after", !held.classList.contains("obeya-armed") && !p.d.querySelector(".obeya-armed, .obeya-ghost, .obeya-drop-end, .obeya-drop-before"));
  pointer(p, cardOf(p, 456), "pointerup", 200, 400);
  await p.wait(500);
  await p.quiet();
  check("and let go, nothing moves", inCol(p, "backlog", 456) && !inCol(p, "next", 456) && !toasted(p, 456));
  // Drawn again while lifted: the copy and the drop line go, and nothing moves.
  const up = cardOf(p, 456);
  under(p, list("next"));
  check("a card lifts and is carried", await lift(p, 456, 400) && !!p.d.querySelector("#obeya-sheet .obeya-ghost") && list("next").classList.contains("obeya-drop-end"));
  check("drawn again while lifted", await redraw(up));
  under(p, list("next"));
  check("the drag ends with it", !p.d.querySelector(".obeya-ghost, .obeya-armed, .obeya-dragging, .obeya-drop-end, .obeya-drop-before"));
  // Let go once the arrow's move is answered, so a move then would be taken.
  await p.quiet();
  pointer(p, cardOf(p, 456), "pointermove", 210, 400);
  pointer(p, cardOf(p, 456), "pointerup", 210, 400);
  await p.wait(500);
  await p.quiet();
  check("and let go, nothing moves", inCol(p, "backlog", 456) && !inCol(p, "next", 456) && !toasted(p, 456));
});

scenario("a hold is not a click, even one that comes later", async (p, check) => {
  await p.drawn();
  await openBoard(p);
  const open = () => p.d.getElementById("obeya-sheet").open && p.route() === "/?view=milestones";
  const title = () => cardOf(p, 456).querySelector(".obeya-bc-title");
  under(p, null);
  // Let go over nothing, and the browser's click comes a task later.
  const c = cardOf(p, 456);
  pointer(p, title(), "pointerdown", 10, 10);
  await lifts(p, c);
  check("a held card lifts", c.classList.contains("obeya-armed"));
  pointer(p, title(), "pointerup", 10, 10);
  await task();
  title().click();
  await p.wait(300);
  check("a click after a hold opens nothing", open());
  // Put back with Escape, then let go: the click opens nothing either.
  check("a held card lifts again", await lift(p, 456, 400));
  p.d.dispatchEvent(new p.w.KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }));
  pointer(p, title(), "pointerup", 10, 10);
  await task();
  title().click();
  await p.wait(300);
  check("a click after Escape opens nothing", open() && !cardOf(p, 456).classList.contains("obeya-armed"));
  // A mouse let go outside the window comes back with no button down: the hold ends.
  pointer(p, title(), "pointerdown", 10, 10, 1, { kind: "mouse" });
  await inHold(0.2)[0];
  pointer(p, title(), "pointermove", 12, 10, 1, { kind: "mouse", buttons: 0 });
  await pastHold(p);
  check("a mouse let go outside the window lifts nothing", !p.d.querySelector("#obeya-sheet .obeya-armed, #obeya-sheet .obeya-holding"));
  // A Ctrl-press is a Mac's menu, never a hold.
  const e = new p.w.MouseEvent("pointerdown", { bubbles: true, cancelable: true, button: 0, buttons: 1, ctrlKey: true, clientX: 10, clientY: 10 });
  Object.defineProperty(e, "pointerId", { value: 1 });
  title().dispatchEvent(e);
  check("a Ctrl-press does not hold", !cardOf(p, 456).classList.contains("obeya-holding"));
  pointer(p, title(), "pointerup", 10, 10);
  // The next plain press is a click again.
  pointer(p, title(), "pointerdown", 10, 10);
  pointer(p, title(), "pointerup", 10, 10);
  title().click();
  check("the next press opens the ticket as usual", await p.until(() => p.route() === "/t/456"));
});

designed("a ticket in an epic ships with its epic", "not built yet", async (p, check) => {
  await p.goto("/t/418");
  const acts = await p.one("#obeya-presses");
  const ships = await p.until(() => { const x = p.d.querySelector("#obeya-topic .obeya-topic-ships"); return x && /Ships with epic #415 in 0\.9/.test(x.textContent) ? x : null; });
  check("the chat's head says it ships with its epic, at its foot", !!ships && ships.parentElement === p.d.getElementById("obeya-topic") && ships === p.d.getElementById("obeya-topic").lastElementChild && !!ships.querySelector(".obeya-epic-id"));
  check("not its actions, which have no release to choose", !/Ships with/.test(acts.textContent) && !acts.querySelector("select"));
  await p.press(".obeya-topic-open");
  const row = await p.until(() => { const r = p.d.querySelector("#obeya-sheet .obeya-sheet-pin .obeya-t-actions"); return r && /Ships with epic #415 in 0\.9/.test(r.textContent) ? r : null; });
  check("the ticket view says so among its presses", !!row && !row.querySelector("select"));
  await p.press("#obeya-sheet .obeya-close");
  await p.goto("/t/455");
  check("a ticket on its own has its release to choose", !!await p.one('#obeya-presses select[aria-label="Release of #455"]'));
  check("and nothing in the head", !p.d.querySelector("#obeya-topic .obeya-topic-ships"));
  await p.goto("/");
  await openBoard(p);
  const card = cardOf(p, 418);
  check("on the board its card has no release choice", !card.querySelector("select") && card.querySelectorAll(".obeya-bc-ctl .obeya-bc-btn").length === 2);
  check("a card on its own has one", !!cardOf(p, 455).querySelector('select[aria-label="Release of #455"]'));
  const sel = foldOf(p, 415).querySelector('summary select[aria-label="Release of epic #415"]');
  check("the epic's head has the release", !!sel);
  const to = [...sel.options].find((o) => /^0\.10/.test(o.textContent));
  sel.value = to.value;
  sel.dispatchEvent(new p.w.Event("change", { bubbles: true }));
  check("which moves the whole epic", await p.until(() => [418, 419, 420].every((n) => inCol(p, "backlog", n))));
});

// ---- The actions row ----

/** The presses of a row as the person reads them, the release by its name, More actions left out. */
const pressNames = (row) => [...row.children].filter((k) => !k.matches(".obeya-more"))
  .map((k) => (k.querySelector("select") ? "Release" : k.textContent.replace(/\s+/g, " ").trim()));

// Refine left the room (D53): neither the row nor its menu offers it.
scenario("no ticket offers Refine", async (p, check) => {
  for (const n of [425, 431, 455]) {
    await p.goto("/t/" + n);
    const row = await p.until(() => { const r = p.d.getElementById("obeya-presses"); return r && !r.hidden && r.textContent.includes("Hold") ? r : null; });
    check("#" + n + " has its presses, and Refine is not one", !!row && !/refine/i.test(row.textContent));
  }
});

designed("the actions row: the safe and common presses first, the decisive ones last", "not built yet", async (p, check) => {
  const row = () => p.d.getElementById("obeya-presses");
  const names = (want) => p.until(() => { const r = row(); const x = r && !r.hidden ? pressNames(r).join("|") : ""; return x === want ? x : null; });
  await p.goto("/t/455");
  check("a ticket in line: Prioritize, Hold, Move to the front, its release, Close ticket", !!await names("Prioritize|Hold|Move to the front|Release|Close ticket"));
  const more = row().querySelector(":scope > .obeya-more");
  check("More actions closes the row, hidden while everything fits", !!more && more === row().lastElementChild && more.hidden
    && more.querySelector("button.obeya-more-btn")?.textContent === "More actions" && more.querySelector("button")?.getAttribute("aria-expanded") === "false");
  check("Hold asks nothing in the row itself", !row().querySelector("input"));
  await p.goto("/t/431");
  check("a paused ticket: Try again, then Close ticket last", !!await names("Prioritize|Hold|Try again|Close ticket"));
  await p.goto("/t/424");
  check("a ticket ready to merge: the preview, then the pull request", !!await names("Prioritize|Hold|Open preview|Open the pull request|Close ticket"));
  const pr = p.byText("#obeya-presses a.obeya-btn", "Open the pull request");
  check("the pull request is a plain press, not the leading one", !!pr && !pr.classList.contains("obeya-primary"));
  await p.press(".obeya-topic-open");
  const sheetRow = await p.until(() => { const r = p.d.querySelector("#obeya-sheet .obeya-sheet-pin .obeya-t-actions"); return r && pressNames(r).length === 6 ? r : null; });
  const inView = sheetRow ? pressNames(sheetRow) : [];
  check("the ticket view has the same order, with the epic it ships with in the release's place (" + inView.join("|") + ")",
    inView[0] === "Prioritize" && inView[1] === "Hold" && /^Ships with epic #421 in 0\.9$/.test(inView[2]) && inView[3] === "Open preview" && inView[4] === "Open the pull request" && inView[5] === "Close ticket");
});

designed("presses that do not fit one line go into More actions", "not built yet", async (p, check) => {
  await p.goto("/t/455");
  await p.find("#obeya-presses .obeya-btn", "Move to the front");
  // jsdom has no layout: three things fit on a line of the ticket view's
  // row, and the rest would wrap onto a second.
  const H = p.w.HTMLElement.prototype;
  const inRow = (e) => !!e.parentElement?.matches("#obeya-sheet .obeya-t-actions");
  Object.defineProperty(H, "offsetTop", { configurable: true, get() {
    if (!inRow(this)) return 0;
    const shown = [...this.parentElement.children].filter((k) => !k.classList.contains("obeya-over") && !k.hidden);
    return shown.indexOf(this) >= 3 ? 40 : 0;
  } });
  Object.defineProperty(H, "offsetHeight", { configurable: true, get() { return inRow(this) ? 30 : 0; } });
  await p.press(".obeya-topic-open");
  const wrap = await p.until(() => { const w = p.d.querySelector("#obeya-sheet .obeya-sheet-pin .obeya-t-actions > .obeya-more"); return w && !w.hidden && w.parentElement.querySelectorAll(".obeya-over").length === 3 ? w : null; });
  const row = wrap && wrap.parentElement;
  const shown = row ? pressNames(row).filter((_, i) => !row.children[i].classList.contains("obeya-over")) : [];
  check("the first stay in the row (" + shown.join("|") + ")", shown.join("|") === "Prioritize|Hold");
  check("the rest leave it", !!row && [...row.querySelectorAll(":scope > .obeya-over")].map((k) => (k.querySelector("select") ? "Release" : k.textContent.trim())).join("|") === "Move to the front|Release|Close ticket");
  const btn = wrap && wrap.querySelector("button.obeya-more-btn"), menu = wrap && wrap.querySelector(".obeya-more-menu");
  check("More actions closes the row and names its menu, a plain group of presses", !!btn && !!menu && wrap === row.lastElementChild && btn.getAttribute("aria-controls") === menu.id && menu.getAttribute("role") === "group" && menu.getAttribute("aria-label") === "More actions");
  const isOpen = () => (typeof menu.showPopover === "function" ? menu.matches(":popover-open") : !menu.hidden);
  check("the menu starts shut, and says so", !!menu && !isOpen() && btn.getAttribute("aria-expanded") === "false");
  btn?.click();
  check("a press opens it, and says so", !!menu && isOpen() && await p.until(() => btn.getAttribute("aria-expanded") === "true"));
  const item = menu && [...menu.querySelectorAll("button.obeya-more-item")].find((b) => b.textContent === "Move to the front");
  const rel = menu && menu.querySelector("label.obeya-more-rel select");
  check("with a stand-in for each press left out, in order", !!item && !item.hasAttribute("role") && !!rel && /^Release/.test(rel.parentElement.textContent)
    && !!(item.compareDocumentPosition(rel) & p.w.Node.DOCUMENT_POSITION_FOLLOWING));
  item?.click();
  check("More actions turns busy while the press it holds is on its way", await p.until(() => btn.getAttribute("aria-busy") === "true"));
  check("a stand-in presses the real one", !!await p.until(() => /#455/.test(p.byText(".obeya-note", "to the front")?.textContent || "")
    && !p.d.getElementById("obeya-sheet").open));
});

designed("Hold asks why in a dialog", "not built yet", async (p, check) => {
  await p.goto("/t/455");
  const dlg = p.d.getElementById("obeya-confirm");
  await p.press("#obeya-presses .obeya-btn", "Hold");
  const form = await p.until(() => dlg.open && dlg.querySelector("form.obeya-hold-form"));
  const why = form && form.querySelector("input.obeya-hold-why");
  check("a dialog asks why, before anything is held", !!form && form.querySelector("h2")?.textContent === "Hold #455" && dlg.getAttribute("aria-labelledby") === form.querySelector("h2").id
    && /reason is posted on the ticket/.test(form.textContent));
  check("the reason is required, and short", !!why && why.required && why.placeholder === "Why hold it?" && why.maxLength === 300 && why.getAttribute("aria-label") === "Why hold #455");
  check("the reason box has the focus", !!why && p.d.activeElement === why);
  const keep = p.byText("#obeya-confirm .obeya-btn", "Keep it going");
  keep?.click();
  check("Keep it going closes it and holds nothing", await p.until(() => !dlg.open) && !p.byText(".obeya-note", "pressed hold"));
  const again = p.byText("#obeya-presses .obeya-btn", "Hold");
  check("and Hold is ready to press again", !!again && !again.disabled && again.getAttribute("aria-busy") !== "true");
  await p.press("#obeya-presses .obeya-btn", "Hold");
  const go = await p.until(() => dlg.open && [...dlg.querySelectorAll("button[type=submit]")].find((b) => b.textContent === "Hold"));
  go?.click();
  await p.wait(300);
  check("with no reason it is not held", dlg.open && !p.byText(".obeya-note", "pressed hold"));
  const box = dlg.querySelector("input.obeya-hold-why");
  box.value = "Waiting on the design review";
  box.dispatchEvent(new p.w.Event("input", { bubbles: true }));
  go.click();
  check("held, the press says it is busy", go.getAttribute("aria-busy") === "true" && go.disabled);
  check("then the dialog closes", await p.until(() => !dlg.open));
  check("and the chat notes the hold", !!await p.find(".obeya-note", "pressed hold on #455"));
});

designed("a press in a filed draft keeps the person in the draft", "not built yet", async (p, check) => {
  await p.drawn();
  await p.say("Add a print button to each ticket");
  await p.press(".obeya-draft .obeya-btn.obeya-primary", "File the ticket");
  const filed = await p.find(".obeya-note", "filed #");
  const n = filed ? (/#(\d+)/.exec(filed.textContent) || [])[1] : null;
  const there = p.route();
  check("the draft has its own address", /^\/c\//.test(there));
  const dlg = p.d.getElementById("obeya-confirm");
  await p.press("#obeya-presses .obeya-btn", "Hold");
  const box = await p.until(() => dlg.open && dlg.querySelector("input.obeya-hold-why"));
  box.value = "Waiting on the design review";
  box.dispatchEvent(new p.w.Event("input", { bubbles: true }));
  [...dlg.querySelectorAll("button[type=submit]")].find((b) => b.textContent === "Hold")?.click();
  // The dialog closes once the hold is made, after the press has opened
  // whatever chat it opens.
  check("the hold on the ticket it filed is made", !!n && await p.until(() => !dlg.open));
  check("and the person is still in the draft", p.route() === there);
});

designed("frozen work is the person's to move and prioritize; its hold stays off", "not built yet", async (p, check) => {
  // On the board a frozen card lifts and moves as any other (D5). A board
  // drawn again during the hold, as when other news comes, ends it; then
  // it is held once more.
  await p.drawn();
  await openBoard(p);
  check("a frozen card has its arrows and its release", !cardOf(p, 440).querySelector(".obeya-bc-ctl").hidden && !!cardOf(p, 440).querySelector('select[aria-label="Release of #440"]'));
  let up = false;
  for (let i = 0; i < 3 && !up; i++) { await p.quiet(); up = await holdAndDrop(p, cardOf(p, 440), col(p, "next").querySelector(".obeya-board-list")); }
  check("a frozen card held for a second lifts", up);
  check("and moves", await p.until(() => inCol(p, "next", 440) && !inCol(p, "current", 440)));
  await p.press("#obeya-sheet .obeya-btn", "Done");
  await p.until(() => !p.d.getElementById("obeya-sheet").open);
  await p.goto("/t/440");
  const row = () => p.d.getElementById("obeya-presses");
  check("a ticket being built has Prioritize, Hold, its release, its preview while that serves (D40) and Close ticket", !!await p.until(() => !row().hidden && pressNames(row()).join("|") === "Prioritize|Hold|Release|Open preview|Close ticket"));
  const hold = p.byText("#obeya-presses .obeya-btn", "Hold");
  check("Hold is off, and says why", !!hold && hold.disabled && hold.title === "Work in progress is never pulled from the production line.");
  check("the frozen band stays over the stream, not in the row", !!p.d.querySelector("#obeya-progress .obeya-frozen") && !row().querySelector(".obeya-frozen"));
  await p.press(".obeya-topic-open");
  const pinRow = await p.until(() => p.d.querySelector("#obeya-sheet .obeya-sheet-pin .obeya-t-actions select") && p.d.querySelector("#obeya-sheet .obeya-sheet-pin .obeya-t-actions"));
  check("the ticket view has its release too, the frozen band over its presses", !!pinRow && !!pinRow.previousElementSibling?.matches(".obeya-frozen") && !pinRow.querySelector(".obeya-frozen")
    && !!p.byText("#obeya-sheet .obeya-sheet-pin .obeya-btn", "Hold")?.disabled);
  await p.press("#obeya-sheet .obeya-close");
  await p.until(() => !p.d.getElementById("obeya-sheet").open);
  const sel = await p.one('#obeya-presses select[aria-label="Release of #440"]');
  const to = sel && [...sel.options].find((o) => /^0\.10/.test(o.textContent));
  sel.value = to.value;
  sel.dispatchEvent(new p.w.Event("change", { bubbles: true }));
  check("its release moves it", await p.until(() => /^0\.10/.test(p.d.querySelector('#obeya-presses select[aria-label="Release of #440"]')?.selectedOptions[0]?.textContent || "")));
  await openBoard(p);
  check("on the board it is there", await p.until(() => inCol(p, "backlog", 440) && !inCol(p, "next", 440)));
  await p.press("#obeya-sheet .obeya-btn", "Done");
  await p.goto("/t/412");
  check("an epic being worked on has its release to choose", !!await p.one('#obeya-presses select[aria-label="Release of epic #412"]') && !!p.byText("#obeya-presses .obeya-btn", "Prioritize"));
});

/** #455's release in its ticket view, and under the chat's box. @param {any} p */
const viewRelease = (p) => p.d.querySelector('#obeya-sheet .obeya-sheet-pin select[aria-label="Release of #455"]');
/** @param {any} p */
const boxRelease = (p) => p.d.querySelector('#obeya-presses select[aria-label="Release of #455"]');

designed("a release chosen in the ticket view is busy until the move is made, as under the box", "not built yet", async (p, check) => {
  await p.goto("/t/455");
  await p.press(".obeya-topic-open");
  const q = () => viewRelease(p), under = () => boxRelease(p);
  const sel = await p.until(q);
  check("the ticket view has its release, free to choose", !!sel && !sel.disabled && sel.getAttribute("aria-busy") !== "true");
  const to = sel && [...sel.options].find((o) => !o.selected && /^0\.9/.test(o.textContent));
  check("and 0.9 among its choices", !!to);
  await p.quiet();
  // The busy state is held only while the move is on its way, so it is
  // caught as it shows rather than polled for.
  let busy = false;
  const seen = () => { const s = q(); if (s && s.disabled && s.getAttribute("aria-busy") === "true") busy = true; };
  const watch = new p.w.MutationObserver(seen);
  watch.observe(p.d.getElementById("obeya-sheet"), { subtree: true, childList: true, attributes: true, attributeFilter: ["aria-busy", "disabled"] });
  sel.value = to.value;
  sel.dispatchEvent(new p.w.Event("change", { bubbles: true }));
  check("the release shows it is busy and is off while it moves", await p.until(() => busy));
  watch.disconnect();
  check("then it is in 0.9, and its release is free again", !!await p.until(() => { const s = under(); return s && !s.disabled && s.getAttribute("aria-busy") !== "true" && /^0\.9/.test(s.selectedOptions[0]?.textContent || ""); }));
  if (p.d.getElementById("obeya-sheet").open) await p.press("#obeya-sheet .obeya-close");
  await p.until(() => !p.d.getElementById("obeya-sheet").open);
  await openBoard(p);
  // Last of the work not finished: the finished follow the separator.
  const last = () => { const all = [...col(p, "next").querySelector(".obeya-board-list").children], sep = all.findIndex((e) => e.matches(".obeya-board-sep")); return all[(sep < 0 ? all.length : sep) - 1]; };
  check("on the board it is last in 0.9, as a release chosen under the box puts it",
    await p.until(() => inCol(p, "next", 455) && last()?.dataset.obeyaN === "455"));
});

designed("a view opened while a release moves from the ticket view stays open once the move is made", "not built yet", async (p, check) => {
  const sheet = () => p.d.getElementById("obeya-sheet");
  await p.goto("/t/455");
  await p.press(".obeya-topic-open");
  await p.until(() => viewRelease(p));
  await p.quiet();
  // The menu with the board's press is open over the ticket view.
  p.d.getElementById("obeya-milestones").click();
  const board = await p.find("#obeya-mega .obeya-btn", "Open the Milestones view");
  const sel = viewRelease(p), to = sel && [...sel.options].find((o) => !o.selected);
  check("the ticket view is open, with another release to choose, and the board's press", !!to && sheet().open && !!board);
  // The board is opened as the release shows it is busy: the move is on its way.
  let opened = false;
  const watch = new p.w.MutationObserver(() => {
    const s = viewRelease(p);
    if (!opened && s && s.getAttribute("aria-busy") === "true") { opened = true; board.click(); }
  });
  watch.observe(sheet(), { subtree: true, childList: true, attributes: true, attributeFilter: ["aria-busy", "disabled"] });
  sel.value = to.value;
  sel.dispatchEvent(new p.w.Event("change", { bubbles: true }));
  check("the board opens while the move is on its way", await p.until(() => opened && sheet().open && cols(p).length === 3));
  watch.disconnect();
  check("once moved, under the box", await p.until(() => boxRelease(p)?.selectedOptions[0]?.textContent === to.textContent && !boxRelease(p).disabled));
  await p.quiet();
  check("the board stays open, with its address", sheet().open && cols(p).length === 3 && p.route() === "/t/455?view=milestones");
});

designed("while a release moves from the ticket view it shows the release the ticket is in now, then the new one", "not built yet", async (p, check) => {
  await p.goto("/t/455");
  await p.press(".obeya-topic-open");
  const q = () => viewRelease(p);
  await p.until(q);
  await p.quiet();
  const sel = q();
  const now = sel?.selectedOptions[0]?.textContent || "";
  const to = sel && [...sel.options].find((o) => !o.selected);
  check("the ticket view shows its release now, and another to choose", !!now && !!to);
  // Each time the release shows it is busy, what it shows is read then. Until
  // industry has made the move it is the release the ticket is in now. The
  // reads that follow the move can draw the new one before the press ends,
  // so busy readings may end on it, but never start on it or go back. The
  // whole move is watched, so every machine reads every busy redraw.
  const shown = [];
  const seen = () => { const s = q(); if (s && s.disabled && s.getAttribute("aria-busy") === "true") shown.push(s.selectedOptions[0]?.textContent || ""); };
  const watch = new p.w.MutationObserver(seen);
  watch.observe(p.d.getElementById("obeya-sheet"), { subtree: true, childList: true, attributes: true, attributeFilter: ["aria-busy", "disabled"] });
  sel.value = to.value;
  sel.dispatchEvent(new p.w.Event("change", { bubbles: true }));
  const busy = await p.until(() => shown.length > 0);
  const done = !!await p.until(() => { const s = boxRelease(p); return s && !s.disabled && s.selectedOptions[0]?.textContent === to.textContent; });
  watch.disconnect();
  const moved = shown.findIndex((t) => t !== now);
  check("while it moves it is off, and shows the release it is in now", busy && shown[0] === now && (moved < 0 || shown.slice(moved).every((t) => t === to.textContent)));
  check("once moved, the release shows the new one", done);
  if (!p.d.getElementById("obeya-sheet").open) await p.press(".obeya-topic-open");
  check("and so does the ticket view, opened again", !!await p.until(() => { const s = q(); return s && !s.disabled && s.selectedOptions[0]?.textContent === to.textContent; }));
});

designed("a release chosen in the ticket view closes the view on the ticket's chat, as a press there does", "not built yet", async (p, check) => {
  const sheet = () => p.d.getElementById("obeya-sheet");
  const q = () => viewRelease(p);
  await p.goto("/t/455");
  await p.press(".obeya-topic-open");
  await p.until(q);
  // The view may be drawn again as its reads land, so its release is read
  // once the page is quiet, as a person would choose it.
  await p.quiet();
  const sel = q();
  check("the ticket view is open, with its address", !!sel && sheet().open && p.route() === "/t/455?view=ticket");
  // Whichever release it is not in now.
  const to = sel && [...sel.options].find((o) => !o.selected);
  check("another release to choose", !!to);
  // Focus is on the release, as a person choosing it has it there.
  sel.focus();
  sel.value = to.value;
  sel.dispatchEvent(new p.w.Event("change", { bubbles: true }));
  check("once moved, the view closes on the ticket's chat", await p.until(() => !sheet().open && p.route() === "/t/455"
    && boxRelease(p)?.selectedOptions[0]?.textContent === to.textContent));
  check("the focus is not left in the closed view", !sheet().contains(p.d.activeElement));
  // The view's address is replaced, as its close button does: back does not
  // open it again.
  await traverse(p, p.back);
  check("so back does not open it again", p.route() === "/t/455" && !sheet().open);
});

// ---- Closing a ticket (D15) ----

/** The Close dialog, once open. @param {any} p */
const closing = (p) => p.until(() => { const d = p.d.getElementById("obeya-closing"); return d && d.open && d.querySelector("form.obeya-close-form") ? d : null; });
/** Chooses how to close it, as a person clicks the radio. @param {any} p @param {HTMLDialogElement} dlg @param {string} label */
function closeAs(p, dlg, label) {
  const l = [...dlg.querySelectorAll("label.obeya-close-kind")].find((x) => x.textContent.trim() === label);
  l?.querySelector("input")?.click();
  return l;
}
/** Sets a field as typing would. @param {any} p @param {HTMLInputElement | HTMLTextAreaElement} f @param {string} v */
function fill(p, f, v) { f.value = v; f.dispatchEvent(new p.w.Event("input", { bubbles: true })); }
/** Presses the dialog's Close #n, which asks first. @param {any} p @param {HTMLDialogElement} dlg */
const submitClose = (p, dlg) => dlg.querySelector("form").dispatchEvent(new p.w.Event("submit", { cancelable: true }));
/** The question that asks first, once open. @param {any} p */
const asked = (p) => p.until(() => { const d = p.d.getElementById("obeya-confirm"); return d.open && d.querySelector("h2") ? d : null; });

designed("Close ticket is offered last, off with why for work under way and for an epic with open tickets", "not built yet", async (p, check) => {
  await p.goto("/t/440");
  const off = await p.find("#obeya-presses .obeya-btn", "Close ticket");
  check("work being built offers Close ticket, off, and says why", !!off && off.disabled && off.title === "#440 is being worked on. It can be closed once that ends.");
  await p.press(".obeya-topic-open");
  const inView = await p.find("#obeya-sheet .obeya-sheet-pin .obeya-btn", "Close ticket");
  check("the ticket view offers it the same", !!inView && inView.disabled && inView.title === off?.title);
  await p.press("#obeya-sheet .obeya-close");
  await p.goto("/t/415");
  const epic = await p.find("#obeya-presses .obeya-btn", "Close epic");
  check("an epic with open tickets offers Close epic, off, and says why (" + epic?.title + ")", !!epic && epic.disabled && epic.title === "Epic #415 has 3 open tickets. Close them first.");
  check("as the last of the epic's presses", !!epic && epic === [...p.d.getElementById("obeya-presses").children].filter((k) => !k.matches(".obeya-more")).pop());
  await p.goto("/t/455");
  const on = await p.find("#obeya-presses .obeya-btn", "Close ticket");
  check("a ticket in line can be closed", !!on && !on.disabled && !on.classList.contains("obeya-primary"));
});

designed("closing a ticket as done with a note asks first, and shows in the logbook", "not built yet", async (p, check) => {
  await p.goto("/t/455");
  await p.press("#obeya-presses .obeya-btn", "Close ticket");
  let dlg = await closing(p);
  const h = dlg && dlg.querySelector("h2");
  check("a dialog of its own, named Close #455", !!h && h.textContent === "Close #455" && dlg.getAttribute("aria-labelledby") === h.id);
  const kinds = dlg ? [...dlg.querySelectorAll("label.obeya-close-kind")] : [];
  check("the type as three radio buttons, one to choose", kinds.map((l) => l.textContent.trim()).join("|") === "Done|Not planned|Duplicate"
    && kinds.every((l) => { const r = l.querySelector("input"); return r.type === "radio" && r.required && !r.checked; }));
  const note = dlg && dlg.querySelector("textarea");
  check("a note, optional and at most 2000 characters", !!note && !note.required && note.maxLength === 2000 && note.closest("label")?.textContent.startsWith("Note (optional)"));
  check("no Duplicate of until Duplicate is chosen", !!dlg && dlg.querySelector(".obeya-close-dup").hidden);
  const go = dlg && [...dlg.querySelectorAll(".obeya-confirm-foot button")].find((b) => b.textContent === "Close #455");
  check("Keep it open and Close #455, which is the danger", !!dlg && !!p.byText("#obeya-closing .obeya-confirm-foot .obeya-btn", "Keep it open") && !!go && go.classList.contains("obeya-danger"));
  p.byText("#obeya-closing .obeya-btn", "Keep it open")?.click();
  check("Keep it open closes it and closes nothing", await p.until(() => !p.d.getElementById("obeya-closing").open) && !p.byText(".obeya-note", "closed #455"));
  await p.press("#obeya-presses .obeya-btn", "Close ticket");
  dlg = await closing(p);
  submitClose(p, dlg);
  await p.wait(300);
  check("with no type chosen it asks nothing yet", dlg.open && !p.d.getElementById("obeya-confirm").open);
  closeAs(p, dlg, "Done");
  fill(p, dlg.querySelector("textarea"), "Done in #446 along the way.");
  submitClose(p, dlg);
  const q = await asked(p);
  check("it asks first: Close #455 as done?", q?.querySelector("h2")?.textContent === "Close #455 as done?" && /One comment is posted on the ticket: the note, then who closed it and how\./.test(q.textContent));
  const yes = q && [...q.querySelectorAll("button")].find((b) => b.textContent === "Close #455");
  check("Keep it open or Close #455 there too, the danger last", !!yes && yes.classList.contains("obeya-danger") && !!p.byText("#obeya-confirm .obeya-btn", "Keep it open"));
  yes?.click();
  check("the press shows it is busy", !!yes && yes.getAttribute("aria-busy") === "true" && yes.disabled);
  check("then both dialogs close", await p.until(() => !p.d.getElementById("obeya-confirm").open && !p.d.getElementById("obeya-closing").open));
  check("industry's sentence shows", !!await p.until(() => p.all(".obeya-toast").find((t) => !t.hidden && t.textContent.includes("#455 is closed as done."))));
  check("the chat notes it", !!await p.find(".obeya-note", "closed #455 as done"));
  const pill = await p.until(() => { const x = p.d.querySelector("#obeya-log .obeya-log-meta .obeya-pill"); return x && x.textContent === "Closed (done)" ? x : null; });
  check("the logbook's pill reads Closed (done)", !!pill);
  const evs = p.all("#obeya-log .obeya-log-tl > .obeya-log-ev");
  const last = evs[evs.length - 1], before = evs[evs.length - 2];
  check("the note shows in the one comment industry posts, with who closed it", !!before && / commented /.test(before.querySelector(".obeya-log-ev-head")?.textContent || "") && /Done in #446 along the way\./.test(before.textContent) && /alice closed this as completed\./.test(before.textContent));
  check("then the closing, by whom and as what", !!last && last.classList.contains("obeya-log-closed") && /alice closed this as done/.test(last.textContent));
  check("nothing is left to close", await p.until(() => !p.byText("#obeya-presses .obeya-btn", "Close ticket")));
  await openBoard(p);
  check("it leaves its release", !cardOf(p, 455) && !!cardOf(p, 456));
});

designed("closing as a duplicate needs the ticket, and refuses itself", "not built yet", async (p, check) => {
  await p.goto("/t/446");
  await p.press("#obeya-presses .obeya-btn", "Close ticket");
  const dlg = await closing(p);
  const dupRadio = dlg.querySelector('input[value="duplicate"]');
  dupRadio?.focus();
  closeAs(p, dlg, "Duplicate");
  check("choosing it keeps focus on the radio", p.d.activeElement === dupRadio);
  const wrap = dlg.querySelector(".obeya-close-dup"), dup = wrap && wrap.querySelector("input");
  check("Duplicate of shows, and is required", !!dup && !wrap.hidden && dup.required && /^Duplicate of/.test(wrap.textContent));
  const list = dup && p.d.getElementById(dup.getAttribute("list") || "");
  check("it suggests from a list of its own", !!list && list.tagName === "DATALIST");
  fill(p, dup, "search box");
  const opts = await p.until(() => { const o = [...list.querySelectorAll("option")].map((x) => x.value); return o.length ? o : null; });
  check("a few words suggest the open tickets that match (" + (opts || []).join(", ") + ")", (opts || []).join() === "#432 Search box in the top bar");
  fill(p, dup, "#44");
  const nums = await p.until(() => { const o = [...list.querySelectorAll("option")].map((x) => x.value); return o.length ? o : null; });
  check("a number suggests by its digits, never the ticket itself (" + (nums || []).join(", ") + ")", !!nums && nums.every((v) => v.startsWith("#44")) && !nums.some((v) => v.startsWith("#446 ")) && nums.some((v) => v.startsWith("#443 ")));
  fill(p, dup, "");
  submitClose(p, dlg);
  await p.until(() => dup.validationMessage === "Name the ticket it duplicates.");
  await p.wait(300);
  check("with no ticket named it says so and asks nothing", dup.validationMessage === "Name the ticket it duplicates." && !p.d.getElementById("obeya-confirm").open);
  closeAs(p, dlg, "Done");
  submitClose(p, dlg);
  let q = await asked(p);
  check("choosing Done then, the hidden field no longer holds it back", q?.querySelector("h2")?.textContent === "Close #446 as done?");
  p.byText("#obeya-confirm .obeya-btn", "Keep it open")?.click();
  await p.until(() => !p.d.getElementById("obeya-confirm").open);
  closeAs(p, dlg, "Duplicate");
  fill(p, dup, "#446");
  submitClose(p, dlg);
  await p.until(() => dup.validationMessage === "#446 cannot duplicate itself.");
  await p.wait(300);
  check("it cannot duplicate itself", dup.validationMessage === "#446 cannot duplicate itself." && !p.d.getElementById("obeya-confirm").open);
  fill(p, dup, "#999");
  submitClose(p, dlg);
  q = await asked(p);
  check("a number asks first", q?.querySelector("h2")?.textContent === "Close #446 as a duplicate of #999?");
  p.byText("#obeya-confirm .obeya-btn.obeya-danger", "Close #446")?.click();
  const err = await p.until(() => { const e = dlg.querySelector(".obeya-close-error"); return e && !e.hidden && e.textContent ? e : null; });
  check("a refusal shows its sentence in the dialog, which stays", !!err && err.textContent === "There is no ticket #999 here." && dlg.open && !p.d.getElementById("obeya-confirm").open);
  fill(p, dup, "#432 Search box in the top bar");
  submitClose(p, dlg);
  q = await asked(p);
  check("a suggestion names its ticket", q?.querySelector("h2")?.textContent === "Close #446 as a duplicate of #432?" && /One comment is posted on the ticket: “Duplicate of #432”, then who closed it and how\./.test(q.textContent));
  p.byText("#obeya-confirm .obeya-btn.obeya-danger", "Close #446")?.click();
  check("closed, the dialog goes", await p.until(() => !dlg.open));
  check("industry's sentence shows", !!await p.until(() => p.all(".obeya-toast").find((t) => !t.hidden && t.textContent.includes("#446 is closed as a duplicate of #432."))));
  check("the logbook's pill reads Closed (duplicate)", !!await p.until(() => p.d.querySelector("#obeya-log .obeya-log-meta .obeya-pill")?.textContent === "Closed (duplicate)"));
  const ev = await p.until(() => p.d.querySelector("#obeya-log .obeya-log-closed"));
  check("the comment says what it duplicates", !!p.all("#obeya-log .obeya-log-ev:not(.obeya-log-closed)").find((e) => /Duplicate of #432\./.test(e.textContent)));
  const link = ev && ev.querySelector(".obeya-log-dup a");
  check("and the closing links to that ticket here", !!ev && /closed this as a duplicate/.test(ev.textContent) && /^Duplicate of #432$/.test(ev.querySelector(".obeya-log-dup")?.textContent.trim() || "") && !!link && !link.target);
  // Closed, it has left the line: no stage is current, and none shipped.
  const shut = (sel) => { const sn = p.all(sel + " .obeya-sn"); return sn.length > 0 && !sn.some((x) => /\bobeya-(now|wait|stop|done)\b/.test(x.className)); };
  check("the chat's stages: none current, none ticked", !!await p.until(() => shut("#obeya-progress")));
  await p.press(".obeya-topic-open");
  check("nor in the ticket view", !!await p.until(() => p.d.getElementById("obeya-sheet").open && shut("#obeya-sheet .obeya-sheet-pin")));
  check("whose pill reads Closed (duplicate)", !!await p.until(() => p.byText("#obeya-sheet .obeya-sheet-meta .obeya-pill", "Closed (duplicate)")));
  await p.press("#obeya-sheet .obeya-close");
  await p.until(() => !p.d.getElementById("obeya-sheet").open);
  link?.click();
  check("which opens it", await p.until(() => p.route() === "/t/432"));
});

designed("closing a ticket in review as not planned, from the ticket view", "not built yet", async (p, check) => {
  await p.goto("/t/424");
  await p.press(".obeya-topic-open");
  await p.press("#obeya-sheet .obeya-sheet-pin .obeya-btn", "Close ticket");
  let dlg = await closing(p);
  closeAs(p, dlg, "Not planned");
  submitClose(p, dlg);
  let q = await asked(p);
  check("it asks first: Close #424 as not planned?", q?.querySelector("h2")?.textContent === "Close #424 as not planned?");
  check("with no note, the one comment says who closed it and how", !!q && /One comment is posted on the ticket: who closed it and how\./.test(q.textContent));
  p.byText("#obeya-confirm .obeya-btn.obeya-danger", "Close #424")?.click();
  check("the dialogs and the ticket view close", await p.until(() => !dlg.open && !p.d.getElementById("obeya-confirm").open && !p.d.getElementById("obeya-sheet").open));
  check("industry's sentence says its change stays open", !!await p.until(() => p.all(".obeya-toast").find((t) => !t.hidden && t.textContent.includes("#424 is closed as not planned.") && t.textContent.includes("Its change #454 stays open."))));
  check("the logbook's pill reads Closed (not planned)", !!await p.until(() => p.d.querySelector("#obeya-log .obeya-log-meta .obeya-pill")?.textContent === "Closed (not planned)"));
  p.d.getElementById("obeya-tasks-btn").click();
  await p.press("#obeya-mega .obeya-btn", "View all tasks");
  const rows = await p.until(() => { const r = p.all("#obeya-list-body tbody tr"); return p.d.getElementById("obeya-list").open && r.length ? r : null; });
  const nums = (rows || []).map((r) => (r.cells[0]?.textContent || "").trim());
  check("it leaves All tasks (" + nums.join(", ") + ")", !nums.includes("#424") && nums.includes("#431"));
  p.d.getElementById("obeya-list-close").click();
  await p.until(() => !p.d.getElementById("obeya-list").open);
  // A ticket that needs the person leaves Needs you once closed.
  const need = await p.until(() => p.byText("#obeya-attn .obeya-row", "#431"));
  check("#431 needs the person", !!need);
  need?.click();
  await p.until(() => /#431/.test(p.d.getElementById("obeya-topic").textContent));
  await p.press("#obeya-presses .obeya-btn", "Close ticket");
  dlg = await closing(p);
  closeAs(p, dlg, "Done");
  submitClose(p, dlg);
  q = await asked(p);
  p.byText("#obeya-confirm .obeya-btn.obeya-danger", "Close #431")?.click();
  check("closed, it leaves Needs you", await p.until(() => !dlg.open && !p.byText("#obeya-attn .obeya-row", "#431")));
});

// A factory kept by labels alone (D25): industry lists no press on its
// tickets and plans no releases, so a ticket keeps only what is not
// industry's to press, its preview and its pull request.
designed("a factory kept by labels alone offers no press on a ticket", "not built yet", async (p, check) => {
  await p.goto("/t/424", "labels-only");
  const row = () => p.d.getElementById("obeya-presses");
  check("a ticket in review has only its preview and its pull request", !!await p.until(() => !row().hidden && pressNames(row()).join("|") === "Open preview|Open the pull request"));
  await p.press(".obeya-topic-open");
  const sheetRow = await p.until(() => { const r = p.d.querySelector("#obeya-sheet .obeya-sheet-pin .obeya-t-actions"); return r && pressNames(r).length ? r : null; });
  check("and so has its ticket view", !!sheetRow && pressNames(sheetRow).join("|") === "Open preview|Open the pull request");
  await p.press("#obeya-sheet .obeya-close");
  await p.goto("/t/431?view=ticket", "labels-only");
  // Its logbook comes with industry's view, and so would its presses.
  const pin = await p.until(() => /Paused at step 10/.test(p.d.getElementById("obeya-sheet").textContent) && p.d.querySelector("#obeya-sheet .obeya-sheet-pin .obeya-progress") && p.d.querySelector("#obeya-sheet .obeya-sheet-pin"));
  const left = pin ? [...pin.querySelectorAll(".obeya-t-actions .obeya-btn")].map((x) => x.textContent.trim()) : null;
  check("a stopped ticket offers no Try again, Hold, Prioritize or Close (" + (left || []).join("|") + ")", !!left && !left.length);
  await p.press("#obeya-sheet .obeya-close");
  await p.goto("/?view=milestones", "labels-only");
  check("its board says it plans no releases", !!await p.find("#obeya-sheet .obeya-board-none", "This factory plans no releases."));
});

// Industry could not read a ticket's pull requests (its view says
// changes_unread) and sends none: its chat and its ticket view say they
// cannot be read where they would be, never that it has none (hard rule 4).
designed("a ticket whose pull requests could not be read says so, never that it has none", "not built yet", async (p, check) => {
  const said = "The pull requests cannot be read now.";
  await p.goto("/t/424");
  check("read, a ticket in review offers its pull request in its chat and says nothing of it",
    !!await p.find("#obeya-presses a.obeya-btn", "Open the pull request") && !p.byText("#obeya-progress .obeya-pending", said));
  await p.goto("/t/424?view=ticket");
  check("and so does its ticket view",
    !!await p.find("#obeya-sheet .obeya-sheet-pin .obeya-btn", "Open the pull request") && !p.byText("#obeya-sheet .obeya-pending", said));
  await p.goto("/t/424", "changes-unread");
  const inChat = await p.find("#obeya-progress .obeya-pending", said);
  check("not read, its chat says they cannot be read, under its progress", !!inChat && inChat.textContent === said && !inChat.closest("[hidden]"));
  check("and its presses offer no pull request, the others standing",
    !!await p.find("#obeya-presses .obeya-btn", "Open preview") && !p.byText("#obeya-presses a.obeya-btn", "Open the pull request"));
  await p.goto("/t/424?view=ticket", "changes-unread");
  const line = await p.find("#obeya-sheet .obeya-sheet-pin .obeya-pending", said);
  check("its ticket view says so too, over its presses", !!line && line.textContent === said && !!line.nextElementSibling?.matches(".obeya-t-actions"));
  const detail = p.d.querySelector("#obeya-sheet .obeya-sheet-pin .obeya-detail");
  check("and shows no pull request", !p.byText("#obeya-sheet .obeya-btn", "Open the pull request") && !!detail && !/pull request/i.test(detail.textContent));
  check("its other presses stand", !!p.byText("#obeya-sheet .obeya-sheet-pin .obeya-btn", "Open preview"));
});

// Industry left two tickets out of its answers, as it could not read them
// (left_out, OB-66): the board and every list of tickets say them by
// number, each linked to its ticket with industry's why as its title, never
// leaving them out silently. #444's own read failed (a row's unread) and
// it shows unreadable, never as it was last read; #424's pull requests read
// in part (changes_unread) and it says so (hard rule 4).
designed("tickets industry could not read are said, never left out or shown as last read", "not built yet", async (p, check) => {
  const line = "2 tickets cannot be read now: #455, #456";
  const said = (sel) => p.until(() => p.all(sel + " p.obeya-no-comments").find((x) => x.textContent.startsWith("2 tickets cannot")));
  const linked = (el) => [...el.querySelectorAll("a.obeya-ref-chip.obeya-ticket")].map((a) => [a.textContent, a.title, /\/t\/45[56]$/.test(a.getAttribute("href").replace(/^#/, ""))]);
  const want = [["#455", "more than the read takes", true], ["#456", "the code host's answer could not be read", true]];
  await p.goto("/?view=milestones");
  await p.until(() => cols(p).length === 3);
  check("read whole, the board says nothing of it", !p.byText("#obeya-sheet p", "cannot be read now:"));
  await p.goto("/?view=milestones", "left-out");
  const board = await said("#obeya-sheet .obeya-board-body");
  check("the board says the tickets left out, by number", !!board && board.textContent === line);
  check("each a link to its ticket, with industry's why as its title", !!board && JSON.stringify(linked(board)) === JSON.stringify(want));
  check("and over the columns, which hold neither", !!board && !!board.nextElementSibling?.matches(".obeya-board-cols") && !p.all("#obeya-sheet .obeya-board-card .obeya-bc-title .obeya-id").some((c) => /^#45[56]$/.test(c.textContent)));
  const card = await p.until(() => p.all("#obeya-sheet .obeya-board-card").find((c) => c.querySelector(".obeya-bc-title .obeya-id")?.textContent === "#444"));
  check("a ticket whose own read failed is on the board, unreadable", !!card && card.querySelector(".obeya-bc-state")?.textContent === "unreadable");
  await p.goto("/?list=tasks", "left-out");
  const list = await said("#obeya-list-body");
  check("every list of tickets says them too, over its rows", !!list && list.textContent === line && JSON.stringify(linked(list)) === JSON.stringify(want) && !!list.nextElementSibling?.matches("table"));
  const row = await p.until(() => p.all("#obeya-list-body tbody tr").find((r) => r.cells[0]?.textContent === "#444"));
  check("and lists the unreadable ticket as Unreadable", !!row && !!row.querySelector(".obeya-tag")?.textContent.includes("Unreadable"));
  check("never the tickets left out", !p.all("#obeya-list-body tbody tr").some((r) => /^#45[56]$/.test(r.cells[0]?.textContent || "")));
  await p.goto("/?list=chats", "left-out");
  await p.until(() => p.all("#obeya-list-body tbody tr").length > 0);
  check("a list of chats does not", !p.byText("#obeya-list-body p", "cannot be read now:"));
  await p.goto("/t/424", "left-out");
  const pulls = await p.find("#obeya-progress .obeya-pending", "The pull requests cannot be read now.");
  check("a ticket whose pull requests read in part says the rest cannot be read", !!pulls && !pulls.closest("[hidden]"));
});

// The releases could not be read beside the tickets (OB-57): the lists of
// tickets say so over their rows, and no row or ticket hit is said to be in
// no release (hard rule 4).
scenario("tickets whose releases cannot be read say so, never in no release", async (p, check) => {
  const said = "The releases cannot be read now.";
  const line = () => p.until(() => p.all("#obeya-list-body p.obeya-no-comments").find((x) => x.textContent === said));
  const rels = () => {
    const at = p.all("#obeya-list-body thead th").findIndex((th) => th.textContent === "Release");
    return p.all("#obeya-list-body tbody tr").map((r) => r.cells[at]?.textContent);
  };
  await p.goto("/?list=tasks");
  await p.until(() => p.all("#obeya-list-body tbody tr").length > 0);
  check("read whole, the list says nothing of it", !p.byText("#obeya-list-body p", said));
  await p.goto("/?list=tasks", "releases-unread");
  const l = await line();
  check("every list of tickets says the releases cannot be read, over its rows", !!l && !!l.nextElementSibling?.matches("table"));
  await p.until(() => p.all("#obeya-list-body tbody tr").length > 0);
  const all = rels();
  check("its tickets are listed, each release unreadable", all.length > 0 && all.every((x) => x === "Unreadable"));
  check("never in no release", !all.includes("No release"));
  await p.goto("/?list=stage&stage=queue", "releases-unread");
  check("a stage's list says it too", !!await line());
  await p.goto("/?list=chats", "releases-unread");
  await p.until(() => p.all("#obeya-list-body tbody tr").length > 0);
  check("a list of chats does not", !p.byText("#obeya-list-body p", said));
  await p.goto("/", "releases-unread");
  await p.drawn();
  const hits = (await p.search("dark")).filter((h) => h.querySelector(".obeya-num")).map((h) => h.querySelector(".obeya-where")?.textContent || "");
  check("a ticket found by the search is in an unreadable release, never in no release", hits.length > 0 && hits.every((x) => x.startsWith("Unreadable · ")));
});

// Tickets by release, with releases that cannot be read (OB-109): it says
// so in place of its rows, never keeps its placeholder or lists a ticket
// in no release (hard rule 4).
scenario("tickets by release whose releases cannot be read say so, never a placeholder", async (p, check) => {
  const said = "The releases cannot be read now.";
  const none = () => p.until(() => p.all("#obeya-list-body p.obeya-list-none").find((x) => x.textContent === said));
  await p.goto("/?list=release&release=all");
  await p.until(() => p.all("#obeya-list-body tbody tr").length > 0);
  check("read whole, it lists the tickets by release", p.all("#obeya-list-body tbody tr").length > 0 && !p.byText("#obeya-list-body p", said));
  for (const release of ["all", "next"]) {
    await p.goto("/?list=release&release=" + release, "releases-unread");
    check("the releases of " + release + " cannot be read, and it says so", !!await none());
    check("no placeholder is left waiting for them (" + release + ")", !p.all("#obeya-list-body .obeya-list-skel").length);
    check("no ticket is listed in a release it cannot read (" + release + ")", !p.all("#obeya-list-body tbody tr").length && !p.byText("#obeya-list-body", "No release"));
    const title = p.d.getElementById("obeya-list-title").textContent;
    check("its title is plain, never a release it cannot read (" + release + ")", title === (release === "all" ? "Tickets by release" : "Next"));
  }
});

// The Milestones menu and the top bar's Milestones, with releases that
// cannot be read (OB-109): each says so, never waits on its placeholders
// or says the releases are not read yet (hard rule 4).
scenario("the Milestones menu and button whose releases cannot be read say so, never a placeholder", async (p, check) => {
  const said = "The releases cannot be read now.", btn = () => p.d.getElementById("obeya-milestones");
  await p.goto("/");
  check("read whole, the button names the current release", await p.until(() => /Current 0\.8/.test(btn().textContent)));
  await p.goto("/", "releases-unread");
  check("the button says its releases cannot be read", !!await p.until(() => btn().getAttribute("aria-label") === "Milestones. " + said && /Unreadable/.test(btn().textContent)));
  check("it reads Unreadable, never a current one, with the sentence as its title", btn().querySelector(".obeya-live-tag")?.textContent === "Unreadable" && btn().title === said);
  check("and never that they are not read yet", !/not read yet/.test(btn().getAttribute("aria-label") + btn().title));
  btn().click();
  const none = await p.until(() => p.all("#obeya-mega p.obeya-col-none").find((x) => x.textContent === said));
  check("the menu says the releases cannot be read", !!none);
  check("no placeholder is left waiting for them", !p.all("#obeya-mega .obeya-skel, #obeya-mega .obeya-head-skel").length);
  check("no release is shown it cannot read", !p.all("#obeya-mega .obeya-rel-col").length);
});

// ---- Chats ----

designed("a ticket's actions sit under the message box", "not built yet", async (p, check) => {
  await p.goto("/t/431");
  check("a ticket's chat has its presses", !!await p.find("#obeya-presses .obeya-btn", "Try again"));
  const after = (a, b) => !!a && !!b && a.isConnected && b.isConnected && !!(a.compareDocumentPosition(b) & p.w.Node.DOCUMENT_POSITION_FOLLOWING);
  const placed = () => {
    const row = p.d.getElementById("obeya-presses"), box = p.d.querySelector(".obeya-box"), hint = p.d.querySelector(".obeya-hint");
    return !!row && !row.hidden && after(box, row) && after(row, hint) && !box.contains(row) && row;
  };
  const row = await p.until(placed);
  check("right under the box, shown, above the hint", !!row);
  check("outside the box's form, so a press there sends no message", !!row && !row.closest("form#obeya-compose") && !row.closest("#obeya-sheet"));
  const panel = row && row.parentElement;
  const h = panel && panel.querySelector(":scope > h3.obeya-acts-h");
  check("named Actions, the name before the presses", !!panel && panel.matches("section.obeya-acts-panel") && panel.getAttribute("aria-labelledby") === h?.id && h.textContent === "Actions" && h.nextElementSibling === row);
  check("with Prioritize; the release it ships in is in the head", !!p.byText("#obeya-presses .obeya-btn", "Prioritize") && !/Ships with/.test(row.textContent)
    && /Ships with epic #430 in 0\.10/.test(p.d.querySelector("#obeya-topic .obeya-topic-ships")?.textContent || ""));
  await p.press(".obeya-topic-open");
  check("the ticket view opens", await p.until(() => p.d.getElementById("obeya-sheet").open && !!p.byText("#obeya-sheet .obeya-sheet-sec h3", "Comments")));
  check("and has the actions too", !!await p.find("#obeya-sheet .obeya-sheet-pin .obeya-btn", "Try again") && !!p.byText("#obeya-sheet .obeya-sheet-pin .obeya-btn", "Prioritize"));
  await p.press("#obeya-sheet .obeya-close");
  await p.goto("/");
  check("a new chat has none", await p.until(() => { const r = p.d.getElementById("obeya-presses"); return !!r && r.hidden && !r.querySelector("button:not(.obeya-more-btn), select"); }));
  await p.say("Where do the release notes go?");
  // The row hides once the new chat is drawn, a moment after its address.
  const hid = await p.until(() => /^\/c\//.test(p.route()) && p.d.getElementById("obeya-presses").hidden);
  const left = p.d.getElementById("obeya-presses");
  check("nor a chat with nothing filed" + (hid ? "" : " (at " + p.route() + ", the row holds: " + (left ? JSON.stringify(left.textContent) : "nothing") + ")"), hid);
});

designed("an epic's chat has the epic's own actions", "not built yet", async (p, check) => {
  await p.goto("/t/421");
  const sel = await p.one('#obeya-presses select[aria-label="Release of epic #421"]');
  check("its release to choose, as on its head on Milestones", !!sel);
  check("Prioritize", !!p.byText("#obeya-presses .obeya-btn", "Prioritize"));
  check("and no ticket's presses", !["Try again", "Approve", "Hold", "Open the pull request"].some((t) => p.byText("#obeya-presses .obeya-btn", t))
    && !p.d.querySelector('#obeya-presses select[aria-label^="Release of #"]'));
  // Behind Rate limits, which is not being worked on, it can go to the front.
  await p.press("#obeya-presses .obeya-btn", "Move to the front");
  check("Move to the front goes once it is there", await p.until(() => !p.byText("#obeya-presses .obeya-btn", "Move to the front") && !!p.d.querySelector('#obeya-presses select[aria-label="Release of epic #421"]')));
  await p.press("#obeya-presses .obeya-btn", "Prioritize");
  check("Prioritize opens Milestones at the epic", await p.until(() => p.route() === "/t/421?view=milestones" && cols(p).length === 3));
  const group = await p.until(() => foldOf(p, 421)?.closest(".obeya-board-group")?.classList.contains("obeya-found") && foldOf(p, 421).closest(".obeya-board-group"));
  check("its group is outlined and open", !!group && foldOf(p, 421).open);
  check("the epic moved to the front of 0.9", !!foldOf(p, 415) && !!(foldOf(p, 421).compareDocumentPosition(foldOf(p, 415)) & p.w.Node.DOCUMENT_POSITION_FOLLOWING));
  p.back();
  check("back returns to the epic's chat", await p.until(() => p.route() === "/t/421" && !p.d.getElementById("obeya-sheet").open));
  const s2 = await p.one('#obeya-presses select[aria-label="Release of epic #421"]');
  const to = [...s2.options].find((o) => /^0\.10/.test(o.textContent));
  s2.value = to.value;
  s2.dispatchEvent(new p.w.Event("change", { bubbles: true }));
  check("its release moves the whole epic", await p.until(() => /0\.10/.test(p.d.querySelector('#obeya-presses select[aria-label="Release of epic #421"]')?.selectedOptions[0]?.textContent || "")));
  await openBoard(p);
  check("with its tickets", await p.until(() => inCol(p, "backlog", 424) && !inCol(p, "next", 424)));
});

/** The releases a picker offers, by their minor. @param {HTMLSelectElement | null} sel */
const offers = (sel) => (sel ? [...sel.options].map((o) => o.textContent.split(" ")[0]).join(" ") : "");

designed("an epic never goes into the current release, which takes bugs and chores only", "not built yet", async (p, check) => {
  await p.goto("/t/415");
  const sel = await p.one('#obeya-presses select[aria-label="Release of epic #415"]');
  check("an epic's release offers next and the backlog, not current (" + offers(sel) + ")", offers(sel) === "0.9 0.10");
  await p.goto("/t/455");
  const own = await p.one('#obeya-presses select[aria-label="Release of #455"]');
  check("a ticket on its own keeps current as a choice", offers(own) === "0.8 0.9 0.10");
  await p.goto("/");
  await openBoard(p);
  check("on the board an epic's head offers no current", offers(foldOf(p, 436).querySelector("summary select")) === "0.9 0.10");
  check("a card on its own does", offers(cardOf(p, 455).querySelector("select")) === "0.8 0.9 0.10");
  // Held over current, an epic has no place to land there, and the column says why.
  const current = col(p, "current").querySelector(".obeya-board-list"), why = () => col(p, "current").querySelector(".obeya-board-why");
  check("the current column says nothing until then", !!why() && why().hidden);
  const g = foldOf(p, 436).closest(".obeya-board-group");
  under(p, current);
  pointer(p, g.querySelector("summary b"), "pointerdown", 10, 10);
  await lifts(p, g);
  check("an epic held by its head lifts", g.classList.contains("obeya-armed"));
  pointer(p, g, "pointermove", 200, 400);
  const copied = p.d.querySelector("#obeya-sheet .obeya-ghost select"), chosen = g.querySelector("select");
  check("the lifted copy shows the epic's release as chosen (" + (copied && copied.selectedOptions[0]?.textContent) + ")", !!copied && !!chosen
    && copied.value === chosen.value && /^0\.10\b/.test(copied.selectedOptions[0]?.textContent || ""));
  check("over current it shows no drop line", !current.classList.contains("obeya-drop-end") && !p.d.querySelector("#obeya-sheet .obeya-drop-before"));
  check("and the column says why, once", !why().hidden && why().textContent === "The current release takes bugs and chores only." && p.all("#obeya-sheet .obeya-board-why").length === 1);
  pointer(p, g, "pointerup", 200, 400);
  check("let go, the words go", why().hidden);
  await p.wait(500);
  await p.quiet();
  check("and the epic stays where it was", inCol(p, "backlog", 437) && !inCol(p, "current", 437) && !toasted(p, 436));
  // A ticket on its own still goes in, as a patch.
  check("a card on its own held over current lifts", await holdAndDrop(p, cardOf(p, 455), col(p, "current").querySelector(".obeya-board-list")));
  check("and lands there", await p.until(() => inCol(p, "current", 455)));
});

designed("an epic's Ask for a blueprint asks for each of its tickets not started", "not built yet", async (p, check) => {
  const row = () => p.d.getElementById("obeya-presses");
  await p.goto("/t/415");
  const ask = await p.find("#obeya-presses .obeya-btn", "Ask for a blueprint");
  check("an epic with tickets in line has Ask for a blueprint, after Prioritize, and Close epic last", !!ask && !ask.disabled
    && !!await p.until(() => pressNames(row()).join("|") === "Prioritize|Ask for a blueprint|Move to the front|Release|Close epic"));
  await p.press("#obeya-presses .obeya-btn", "Ask for a blueprint");
  check("it shows it is busy while it asks", !!await p.until(() => p.byText("#obeya-presses .obeya-btn", "Ask for a blueprint")?.getAttribute("aria-busy") === "true"));
  check("then says how many it asked for, and why the others were left out", !!await p.until(() => p.all(".obeya-toast").some((t) => !t.hidden
    && t.textContent === "Asked for a blueprint for 2 tickets of epic #415. 1 is already further along and 1 is finished.")));
  check("and is free again", !!await p.until(() => { const b = p.byText("#obeya-presses .obeya-btn", "Ask for a blueprint"); return b && !b.disabled && b.getAttribute("aria-busy") !== "true"; }));
  await p.goto("/t/421");
  const none = await p.find("#obeya-presses .obeya-btn", "Ask for a blueprint");
  check("an epic with no ticket in line has it off, and says why", !!none && none.disabled
    && none.title === "No ticket of epic #421 waits for a blueprint: 1 is already further along and 2 are finished.");
  // A ticket on hold is left out, and the words say so.
  await p.goto("/t/447");
  await p.press("#obeya-presses .obeya-btn", "Ask for a blueprint");
  check("a ticket on hold is left out, and said so", !!await p.until(() => p.all(".obeya-toast").some((t) => !t.hidden
    && t.textContent === "Asked for a blueprint for 1 ticket of epic #447. 1 is on hold.")));
  await p.goto("/t/450");
  check("the held ticket offers to lift the hold, not to hold it", !!await p.find("#obeya-presses .obeya-btn", "Lift the hold")
    && !pressNames(row()).includes("Hold"));
});

// ---- The release presses (D10) ----

const relPress = (p, slot) => col(p, slot)?.querySelector(".obeya-rel-press");
const relWhy = (p, slot) => col(p, slot)?.querySelector(".obeya-ms-release-why");
const toastSays = (p, text) => p.until(() => p.all(".obeya-toast").some((t) => !t.hidden && t.textContent === text));
/** Milestones, once its release presses are drawn. */
async function boardPresses(p, sample) {
  await p.goto("/?view=milestones", sample);
  return p.until(() => cols(p).length === 3 && relPress(p, "next") && relPress(p, "current"));
}
/** Prepares the sample's patch, past its question, until the press reads Approve. */
async function preparePatch(p) {
  await boardPresses(p);
  await p.until(() => !relPress(p, "current").disabled);
  relPress(p, "current").click();
  await p.press("#obeya-confirm .obeya-btn", "Prepare patch 0.8.1");
  return p.until(() => relPress(p, "current")?.textContent === "Approve patch 0.8.1" && !relPress(p, "current").disabled);
}

scenario("the release presses are always there, off with a reason until one can be made", async (p, check) => {
  check("Milestones draws a press on next's head and on current's", !!await boardPresses(p));
  const minor = relPress(p, "next"), patch = relPress(p, "current");
  check("next's is Prepare release 0.9, off while next has open tickets (" + minor.textContent + ")", minor.textContent === "Prepare release 0.9" && minor.disabled);
  check("its reason is its title and one quiet line under it (" + minor.title + ")", /^\d+ tickets in 0\.9 are still open\.$/.test(minor.title)
    && relWhy(p, "next")?.textContent === minor.title && col(p, "next").querySelectorAll(".obeya-ms-release-why").length === 1);
  check("current's is Prepare patch 0.8.1, on, with no reason", patch.textContent === "Prepare patch 0.8.1" && !patch.disabled && !patch.title && !relWhy(p, "current"));
  check("the backlog has none", !col(p, "backlog").querySelector(".obeya-rel-press"));
  check("a factory whose releases do not roll on their own says nothing of it", !p.d.querySelector("#obeya-sheet .obeya-ms-roll"));
});

scenario("Prepare asks first, and then the press turns into Approve", async (p, check) => {
  await boardPresses(p);
  await p.until(() => !relPress(p, "current").disabled);
  const dlg = p.d.getElementById("obeya-confirm");
  relPress(p, "current").click();
  check("it asks first", !!await p.until(() => dlg.open && dlg.querySelector("h2")?.textContent === "Prepare patch 0.8.1?"));
  check("in plain words", dlg.textContent.includes("This opens a version bump for 0.8.1. Nothing is released until you approve it."));
  await p.press("#obeya-confirm .obeya-btn", "Not yet");
  check("Not yet leaves it as it was", !dlg.open && relPress(p, "current").textContent === "Prepare patch 0.8.1");
  relPress(p, "current").click();
  await p.press("#obeya-confirm .obeya-btn", "Prepare patch 0.8.1");
  check("the pressed button shows it is busy", !!await p.until(() => p.byText("#obeya-confirm .obeya-btn", "Preparing")?.getAttribute("aria-busy") === "true"
    || relPress(p, "current")?.getAttribute("aria-busy") === "true"));
  check("then says it is prepared", !!await toastSays(p, "The release of 0.8.1 is prepared."));
  check("and the press reads Approve patch 0.8.1", !!await p.until(() => relPress(p, "current")?.textContent === "Approve patch 0.8.1" && !relPress(p, "current").disabled));
  check("only one release can be pending: the minor says why", !!await p.until(() => relPress(p, "next").disabled && relPress(p, "next").title === "A version bump waits to be released."));
});

scenario("the Approve dialog shows the changelog grouped and the UAT link", async (p, check) => {
  check("the patch is prepared", !!await preparePatch(p));
  relPress(p, "current").click();
  const dlg = p.d.getElementById("obeya-release");
  check("Approve opens a dialog of its own", !!await p.until(() => dlg.open && dlg.querySelector("h2")?.textContent === "Approve patch 0.8.1"));
  const pull = dlg.querySelector("a.obeya-rel-pull");
  check("with the version and a link to its version bump", dlg.querySelector(".obeya-confirm-what")?.textContent.startsWith("Version 0.8.1")
    && !!pull && pull.textContent === "Open the version bump #480" && pull.href.endsWith("/pull/480") && pull.target === "_blank");
  const groups = [...dlg.querySelectorAll(".obeya-rel-log h4")].map((h) => h.textContent);
  check("the changelog grouped, a patch's as Bugs and Chores only (" + groups.join(", ") + ")", groups.join("|") === "Bugs|Chores");
  const lines = (i) => [...dlg.querySelectorAll(".obeya-rel-log ul")][i]?.textContent.split("#").filter(Boolean).map((t) => "#" + t.trim()) || [];
  check("each line #n and its title (" + lines(0).join(", ") + ")", lines(0).join("|") === "#406 Copy keeps the line breaks"
    && lines(1).join("|") === "#407 Newer browser for the checks");
  const done = [...(col(p, "current")?.querySelectorAll(".obeya-board-card.obeya-done .obeya-id") || [])].map((x) => x.textContent);
  check("each of them finished in the current release on the board (" + done.join(", ") + ")", done.includes("#406") && done.includes("#407"));
  check("the notes as Markdown", dlg.querySelector(".obeya-rel-notes strong")?.textContent === "0.8.0");
  const full = p.byText("#obeya-release a.obeya-btn", "Open in a full window");
  check("the UAT link while it serves", !!p.byText("#obeya-release .obeya-btn", "Open UAT") && !!full && full.href === "https://uat-480.acme.tehas/" && full.target === "_blank");
  const go = p.byText("#obeya-release .obeya-confirm-foot .obeya-btn", "Approve");
  check("and Approve, on", !!go && !go.disabled);
  p.byText("#obeya-release .obeya-btn", "Open UAT").click();
  const pv = await p.until(() => { const d = p.d.querySelector("dialog.obeya-preview"); return d && d.open ? d : null; });
  check("Open UAT opens the preview's dialog", !!pv && pv.querySelector("iframe")?.getAttribute("src") === "https://uat-480.acme.tehas/");
  pv?.close();
  p.byText("#obeya-release .obeya-rel-line", "#406").click();
  check("a line opens its ticket in Obeya", !!await p.until(() => p.route().startsWith("/t/406")) && !dlg.open);
});

scenario("Approve asks first, then releases", async (p, check) => {
  await preparePatch(p);
  relPress(p, "current").click();
  const dlg = p.d.getElementById("obeya-release"), ask = p.d.getElementById("obeya-confirm");
  await p.until(() => dlg.open);
  await p.press("#obeya-release .obeya-confirm-foot .obeya-btn", "Approve");
  check("it asks first", !!await p.until(() => ask.open && ask.querySelector("h2")?.textContent === "Release 0.8.1?"));
  check("in plain words", ask.textContent.includes("This merges the version bump as you. The release is tagged."));
  await p.press("#obeya-confirm .obeya-btn", "Not yet");
  check("Not yet keeps the release where it is", !ask.open && dlg.open);
  await p.press("#obeya-release .obeya-confirm-foot .obeya-btn", "Approve");
  await p.press("#obeya-confirm .obeya-btn", "Release 0.8.1");
  check("the pressed button shows it is busy", !!await p.until(() => p.byText("#obeya-confirm .obeya-btn", "Releasing")?.getAttribute("aria-busy") === "true"
    || relPress(p, "current")?.getAttribute("aria-busy") === "true"));
  const under = p.byText("#obeya-release .obeya-confirm-foot .obeya-btn", "Releasing");
  check("while it runs, Approve under it is busy and off, so it is not pressed twice", !!under && under.disabled && under.getAttribute("aria-busy") === "true");
  check("and the question stays: Not yet is off and Escape does not close it", p.byText("#obeya-confirm .obeya-btn", "Not yet")?.disabled === true
    && !ask.dispatchEvent(new p.w.Event("cancel", { cancelable: true })) && ask.open);
  check("then says it is merged", !!await toastSays(p, "The version bump to 0.8.1 is merged. The release is tagged next."));
  check("the dialogs close", !!await p.until(() => !dlg.open && !ask.open));
  check("and the board offers the next patch", !!await p.until(() => relPress(p, "current")?.textContent === "Prepare patch 0.8.2" && !relPress(p, "current").disabled));
});

scenario("a board answer without the release presses shows them as unreadable, off", async (p, check) => {
  check("both are there", !!await boardPresses(p, "presses-unread"));
  const say = "The release presses cannot be read now.";
  for (const [slot, label] of [["next", "Prepare release"], ["current", "Prepare patch"]]) {
    const b = relPress(p, slot);
    check(slot + "'s is " + label + ", off, and says they cannot be read (" + b.textContent + ")", b.textContent === label && b.disabled && b.title === say && relWhy(p, slot)?.textContent === say);
  }
  check("the board still reads", p.all("#obeya-sheet .obeya-board-card").length > 5);
});

// ---- The release roll (D13) ----
const rollOf = (p, slot) => col(p, slot)?.querySelector(".obeya-ms-roll");
/** Moves #n on the board to the release whose name starts with `to`, by its card's release picker. */
function moveCard(p, n, to) {
  const sel = cardOf(p, n)?.querySelector('select[aria-label="Release of #' + n + '"]');
  const o = sel && [...sel.options].find((x) => x.textContent === to || x.textContent.startsWith(to + " "));
  if (!o) return false;
  sel.value = o.value;
  sel.dispatchEvent(new p.w.Event("change", { bubbles: true }));
  return true;
}

scenario("a release that rolls on its own says under its press why it waits, and once it is done", async (p, check) => {
  check("both presses are there", !!await boardPresses(p, "rolling"));
  const patch = await p.until(() => rollOf(p, "current"));
  check("current's patch waits, in industry's words (" + patch?.textContent + ")", patch?.textContent === "Rolls on its own once it is done: 1 ticket in 0.8 is still open."
    && relPress(p, "current").textContent === "Prepare patch 0.8.1" && !relPress(p, "current").disabled);
  const minor = rollOf(p, "next"), why = relWhy(p, "next")?.textContent || "";
  check("next's minor waits too, and the reason its press says is not said twice (" + minor?.textContent + ")", /^\d+ tickets in 0\.9 are still open\.$/.test(why)
    && minor?.textContent === "Rolls on its own once it is done." && col(p, "next").querySelectorAll(".obeya-ms-roll").length === 1);
  check("one quiet line each, under the press", relPress(p, "current").parentElement.contains(patch) && patch.matches("p") && rollOf(p, "backlog") == null);
  check("#440 moves on to 0.9", moveCard(p, 440, "0.9") && await p.until(() => inCol(p, "next", 440)));
  check("then the patch is done, and is prepared on the next pass", !!await p.until(() => rollOf(p, "current")?.textContent === "Done. The version bump is prepared on the next pass."));
});

scenario("a release prepared on its own says so, and so does its Approve, once", async (p, check) => {
  check("both presses are there", !!await boardPresses(p, "rolled"));
  check("current's press is Approve patch 0.8.1", !!await p.until(() => relPress(p, "current")?.textContent === "Approve patch 0.8.1" && !relPress(p, "current").disabled));
  check("under it, when it was prepared on its own (" + rollOf(p, "current")?.textContent + ")", rollOf(p, "current")?.textContent === "Prepared on its own 12 min ago. Approve it to release.");
  check("the minor waits on it", rollOf(p, "next")?.textContent === "Rolls on its own once it is done: Another version bump waits to be released."
    && relPress(p, "next").title === "A version bump waits to be released.");
  relPress(p, "current").click();
  const dlg = p.d.getElementById("obeya-release");
  check("Approve opens its dialog", !!await p.until(() => dlg.open && dlg.querySelector("h2")?.textContent === "Approve patch 0.8.1"));
  const said = [...dlg.querySelectorAll(".obeya-rel-auto")].map((x) => x.textContent);
  check("which says once that it was prepared on its own (" + said.join(" | ") + ")", said.length === 1 && said[0] === "The version bump was prepared on its own 12 min ago, once the release was done."
    && (dlg.textContent.match(/on its own/g) || []).length === 1);
  await p.press("#obeya-release .obeya-btn", "Close");
  check("Close leaves it as it was", !dlg.open && relPress(p, "current").textContent === "Approve patch 0.8.1");
});

scenario("an automatic bump whose release gained a ticket is closed, not released", async (p, check) => {
  await boardPresses(p, "rolled");
  await p.until(() => relPress(p, "current")?.textContent === "Approve patch 0.8.1");
  check("#440 comes back into 0.8", moveCard(p, 440, "0.8") && await p.until(() => inCol(p, "current", 440)));
  await p.until(() => !relPress(p, "current").disabled);
  relPress(p, "current").click();
  const dlg = p.d.getElementById("obeya-release");
  await p.until(() => dlg.open);
  await p.press("#obeya-release .obeya-confirm-foot .obeya-btn", "Approve");
  await p.press("#obeya-confirm .obeya-btn", "Release 0.8.1");
  check("industry's refusal shows, like any other", !!await toastSays(p, "0.8 gained a ticket since the bump was prepared. The bump is closed."));
  await p.press("#obeya-release .obeya-btn", "Close");
  check("the board offers the patch again", !!await p.until(() => relPress(p, "current")?.textContent === "Prepare patch 0.8.1"));
  check("which waits for #440 to roll", !!await p.until(() => rollOf(p, "current")?.textContent === "Rolls on its own once it is done: 1 ticket in 0.8 is still open."));
});

designed("a factory that plans no releases has an empty board, not one that cannot be read", "not built yet", async (p, check) => {
  await p.goto("/?view=milestones", "no-releases");
  const none = await p.find("#obeya-sheet .obeya-board-none", "This factory plans no releases.");
  const sheet = p.d.getElementById("obeya-sheet");
  check("the board says the factory plans no releases", !!none && none.textContent === "This factory plans no releases.");
  check("not that the factory cannot be read", !/Cannot read the factory|cannot reach/.test(sheet.textContent));
  check("nothing to drag and nothing to plan", !sheet.querySelector(".obeya-board-col, .obeya-auto"));
  await p.press("#obeya-sheet .obeya-btn", "Done");
  await p.until(() => !sheet.open);
  await p.press("#obeya-milestones");
  const menu = await p.find("#obeya-mega .obeya-col-none", "This factory plans no releases.");
  check("the Milestones menu says so too", !!menu && !p.byText("#obeya-mega", "Cannot read the factory"));
});

// The releases could not be read beside the tickets (OB-57): the board says
// the releases cannot be read, as the lists do, never that the factory cannot
// (OB-117), and shows no release, no column and no ticket, none of them in no
// release (hard rule 4).
designed("a board whose releases cannot be read is unreadable, with no release and no ticket", "not built yet", async (p, check) => {
  await p.goto("/?view=milestones");
  check("read whole, the board has its releases", !!await p.one("#obeya-sheet .obeya-board-col .obeya-board-card"));
  await p.goto("/?view=milestones", "releases-unread");
  const said = "The releases cannot be read now.", down = await p.find("#obeya-sheet .obeya-board-body p.obeya-no-comments", said);
  const sheet = p.d.getElementById("obeya-sheet");
  check("the board says the releases cannot be read, not the factory", !!down && down.textContent === said && !p.byText("#obeya-sheet", "Cannot read the factory"));
  check("in the board's body, under its title", sheet.querySelector("#obeya-sheet-title")?.textContent === "Milestones" && !sheet.querySelector(".obeya-sheet-meta")?.textContent);
  check("no column, no ticket and nothing to plan", !sheet.querySelector(".obeya-board-col, .obeya-board-card, .obeya-auto, .obeya-sheet-foot"));
  check("no release number and no ticket in no release", !/\d+\.\d+|#\d+|No release/.test(sheet.textContent));
  await p.press("#obeya-sheet .obeya-close");
  check("it closes", !!await p.until(() => !sheet.open));
});

// A factory that plans no releases (OB-120): Tickets by release and the
// top bar's Milestones say so in industry's words, never keep a
// placeholder or put a ticket in a release (hard rule 4).
designed("a factory that plans no releases says so in each view, never a placeholder", "not built yet", async (p, check) => {
  const said = "This factory plans no releases.", btn = () => p.d.getElementById("obeya-milestones");
  const none = () => p.until(() => p.all("#obeya-list-body p.obeya-list-none").find((x) => x.textContent === said));
  await p.goto("/t/455");
  check("read whole, #455 offers its release", !!await p.one('#obeya-presses select[aria-label="Release of #455"]'));
  for (const release of ["all", "next"]) {
    await p.goto("/?list=release&release=" + release, "no-releases");
    check("tickets by release says the factory plans no releases (" + release + ")", !!await none());
    check("no placeholder is left waiting for releases (" + release + ")", !p.all("#obeya-list-body .obeya-list-skel").length);
    check("no ticket is listed in a release (" + release + ")", !p.all("#obeya-list-body tbody tr").length);
    const title = p.d.getElementById("obeya-list-title").textContent;
    check("its title is plain, never a release it does not plan (" + release + ")", title === (release === "all" ? "Tickets by release" : "Next"));
  }
  check("the button says the factory plans no releases", !!await p.until(() => btn().getAttribute("aria-label") === "Milestones. " + said && btn().title === said));
  check("and names no release, nor says they are not read yet", !/\d\.\d|not read yet/.test(btn().textContent + btn().getAttribute("aria-label")));
  // A ticket in no release has none to pick or prioritize; the front of
  // the queue is industry's press, and stays.
  const row = () => p.d.getElementById("obeya-presses"), picks = () => p.d.querySelector("select.obeya-t-rel, .obeya-prio-btn");
  await p.goto("/t/455", "no-releases");
  check("#455 offers Move to the front, but no release or Prioritize", !!await p.until(() => !row().hidden && pressNames(row()).includes("Move to the front")) && !picks());
  check("nor says it ships in a release", !p.d.querySelector(".obeya-t-rel-l, .obeya-topic-ships"));
  await p.goto("/?list=tasks", "no-releases");
  const rows = await p.until(() => { const r = p.all("#obeya-list-body tbody tr"); return r.length ? r : null; });
  const at = rows ? p.all("#obeya-list-body thead th").findIndex((x) => x.textContent === "Release") : -1;
  check("every ticket is in no release", !!rows && at >= 0 && rows.every((r) => r.children[at].textContent === "No release"));
});

// The hello's start for the next release (OB-123): it asks by the next
// release's minor once the releases are read, and is not offered while they
// cannot be read or none is planned, never a guess (hard rule 4).
designed("the hello asks after the next release only once its releases are read", "not built yet", async (p, check) => {
  const btn = () => p.d.getElementById("obeya-milestones");
  const starts = () => p.all(".obeya-hello .obeya-start").map((b) => b.querySelector("b")?.textContent || "");
  await p.goto("/");
  check("read whole, it offers How is 0.9 going?", !!await p.until(() => starts().includes("How is 0.9 going?")));
  for (const [sample, said] of [["releases-unread", "The releases cannot be read now."], ["no-releases", "This factory plans no releases."]]) {
    await p.goto("/", sample);
    check("the releases are known to be " + sample, !!await p.until(() => btn().getAttribute("aria-label") === "Milestones. " + said));
    await p.one(".obeya-hello .obeya-start");
    check("it offers no start about a release (" + sample + ")", !starts().some((t) => /release|How is/.test(t)) && !p.d.querySelector(".obeya-hello .obeya-s-build"));
    check("the other starts stay (" + sample + ")", starts().join("|") === "Start a new ticket|What needs me?");
  }
});

designed("a chat that needs a decision keeps running in the background", "not built yet", async (p, check) => {
  await p.press(".obeya-start", "Start a new ticket");
  await p.press(".obeya-choice", "An idea");
  await p.find(".obeya-say.obeya-bot .obeya-msg", "What should it do?");
  await p.say("Export the board to a spreadsheet");
  check("its row shows it is working", !!await p.one("#obeya-chats .obeya-row .obeya-spin"));
  p.all("#obeya-chats .obeya-row")[1].click();
  const bell = await p.until(() => p.byText("#obeya-attn .obeya-row.obeya-remind.obeya-nudge", "A decision is waiting"));
  check("the reminder shakes under needs you", !!bell && bell.classList.contains("obeya-nudge"));
  bell.click();
  check("opening it shows the choice and clears the reminder", await p.until(() => !!p.d.querySelector(".obeya-choices:not(.obeya-offer) button:not(:disabled)") && !p.byText("#obeya-attn .obeya-row.obeya-remind", "A decision")));
});

designed("a message in the wrong chat is pointed to the right one", "not built yet", async (p, check) => {
  await p.drawn();
  await p.say("Can the dark theme charts use softer colours?");
  check("points to the dark mode chat", !!await p.find(".obeya-say.obeya-bot .obeya-msg", "sounds like what you discussed"));
  await p.press(".obeya-choice", "Continue there");
  check("continued there", await p.until(() => /Dark mode/.test(p.d.querySelector("#obeya-topic .obeya-topic-title").textContent) && !!p.byText(".obeya-msg.obeya-me", "softer colours")));
  await p.reply("softer colours"); // the helper picks it up there first
  await p.say("How is the weather");
  const answer = await p.reply("How is the weather");
  check("no pointing without a fit", !!answer && !/sounds like/.test(answer.textContent));
});

designed("mentions, commands and privacy", "not built yet", async (p, check) => {
  await p.drawn();
  p.type("/ch");
  check("slash autocompletes a shared command with its source", await p.until(() => !!p.byText(".obeya-ac-row", "/check") && !!p.byText(".obeya-ac-row", "from @bobby")));
  p.type("see #bq");
  check("another person's chat is never suggested", !p.byText(".obeya-ac-row", "#bq7k4m9x2"));
  await p.say("Compare with #bq7k4m9x2 and #432");
  await p.reply("Compare with #bq7k4m9x2");
  const notShared = await p.find(".obeya-say.obeya-bot .obeya-md", "Chats are one-to-one");
  check("another person's chat is not shared", !!notShared && notShared.textContent.trim() === "Chats are one-to-one, so that chat is not shared here.");
  check("never says whose chat it is", !!notShared && !/bobby/.test(notShared.textContent));
  await p.say("Compare with #zz9zz9zz9");
  await p.reply("Compare with #zz9zz9zz9");
  const none = await p.until(() => p.all(".obeya-say.obeya-bot .obeya-md").find((m) => m !== notShared && /one-to-one/.test(m.textContent)));
  check("a chat that is not there reads the same, so it never says whether one exists", !!none && none.textContent.trim() === notShared.textContent.trim());
  await p.say("Compare with #hello1234");
  const plain = await p.reply("Compare with #hello1234");
  check("text that cannot be a chat id is not a mention", !!plain && !/one-to-one/.test(plain.textContent));
  check("offers to take a related ticket to its chat", !!await p.find(".obeya-choice", "Start a chat about #432"));
  await p.say("/define weekly: Summarise the week");
  await p.reply("/define weekly");
  await p.say("/commands");
  check("a defined command is listed", !!await p.find(".obeya-cmd-row", "/weekly"));
  const name = await p.one('.obeya-cmd-form input[aria-label="Command name"]');
  check("a command's name takes at most 32 characters, as the server does", !!name && name.maxLength === 32);
  // jsdom reads pattern with the u flag; a browser reads it with v, and drops one that does not compile there.
  let rule = null;
  try { rule = new RegExp(`^(?:${name.getAttribute("pattern")})$`, "v"); } catch { rule = null; }
  check("the form's name rule holds as a browser reads it: weekly and stand-up are taken, Weekly and 1x refused",
    !!rule && rule.test("weekly") && rule.test("stand-up") && !rule.test("Weekly") && !rule.test("1x"));
});

designed("a shared command names who made it, never the chat it was made in", "not built yet", async (p, check) => {
  await p.drawn();
  const chatless = (el) => !!el && el.textContent.includes("from @bobby") && !/chat #|bq7k4m9x2/.test(el.textContent);
  p.type("/ch");
  check("the suggestion says who made it, and no chat", chatless(await p.find(".obeya-ac-row", "/check")));
  await p.say("/check");
  const ran = await p.until(() => /Ran \/check \(from @bobby[^)]*\)/.exec(p.d.body.textContent));
  check("running it says who made it, and no chat", !!ran && ran[0] === "Ran /check (from @bobby)");
  await p.say("/commands");
  check("the commands list says who made it, and no chat", chatless(await p.find(".obeya-cmd-row", "/check")));
});

designed("/status says how the next release stands, as industry's board has it", "not built yet", async (p, check) => {
  await p.drawn();
  await p.say("/status");
  const said = await p.reply("/status");
  check("the next release's tickets finished of all, and the urgent ones", !!said && said.querySelector(".obeya-md").textContent.trim() === "0.9 Ripeä Ilves: 6 of 13 tickets finished. Urgent: #418.");
  await p.goto("/", "left-out");
  await p.say("/status");
  const part = await p.reply("/status");
  check("the tickets that cannot be read are said, never counted as finished", !!part && part.querySelector(".obeya-md").textContent.trim() === "0.9 Ripeä Ilves: 6 of 13 tickets finished. Urgent: #418. 2 tickets cannot be read now.");
});

// The owner's answer A10 (OB-59): a refusal is said as unread, even when its
// body holds a board, and no board is guessed from it (hard rule 4).
designed("a refusal is not shown as a board", "not built yet", async (p, check) => {
  await p.goto("/", "board-refused");
  await p.say("/status");
  const said = await p.reply("/status");
  const text = said ? said.querySelector(".obeya-md").textContent.trim() : "";
  check("it says the release cannot be read", text === "How the next release stands could not be read just now.");
  check("and gives no numbers of a board", !/of \d+ tickets finished|Urgent:/.test(text));
});

designed("markdown, links and copying", "not built yet", async (p, check) => {
  await p.drawn();
  await p.say("**Bold** with `code`, see #427\n\n```\nlet x = 1;\n```\n<script>alert(1)</script>");
  const m = await p.until(() => p.all(".obeya-msg.obeya-me").find((x) => x.querySelector("pre")));
  check("markdown is formatted", !!m.querySelector("strong") && !m.querySelector("b") && !!m.querySelector("p code") && !!m.querySelector("pre"));
  check("markup is escaped, not run", !m.querySelector("script") && m.textContent.includes("<script>"));
  const chip = m.querySelector("a.obeya-ref-chip.obeya-ticket");
  check("a ticket number is a link to its address", !!chip && chip.getAttribute("href").endsWith("/t/427"));
  m.querySelector(".obeya-code-copy").click();
  check("a code block copies its code", await p.until(() => p.copied.length) && p.copied.pop() === "let x = 1;");
  p.byText(".obeya-start", "What needs me") && p.byText(".obeya-start", "What needs me").click();
  await p.press(".obeya-chat-who");
  check("copying a chat gives Name#id, the id with a letter", await p.until(() => p.copied.length) && /^[A-ZÄÖ][a-zäö]+#(?=[0-9]*[a-z])[a-z0-9]{9}$/.test(p.copied.pop() || ""));
  await p.say("Keep `**this**` as it is, and *this* too");
  const k = await p.until(() => p.all(".obeya-msg.obeya-me").find((x) => x.textContent.includes("as it is")));
  check("nothing is formatted inside inline code", !!k.querySelector("code") && k.querySelector("code").textContent === "**this**" && !k.querySelector("code strong") && !!k.querySelector("em"));
});

scenario("search: tickets and one's own chats, by meaning too", async (p, check) => {
  await p.drawn();
  const hits = await p.search("slow");
  check("finds by meaning, marked related", hits.some((h) => /Faster first load/.test(h.textContent) && /related/.test(h.textContent)));
  check("no false match inside a word", !hits.some((h) => /reload/.test(h.textContent)));
  const byPull = await p.search("470");
  check("a pull request's number finds its ticket", byPull.length === 1 && /#440/.test(byPull[0].textContent) && /pull request #470/.test(byPull[0].textContent));
  const both = await p.search("dark"), heads = p.all("#obeya-results .obeya-res-head").map((h) => h.textContent);
  check("one's own chats list above the tickets", heads.length === 2 && /^In your chats/.test(heads[0]) && /^Tickets/.test(heads[1])
    && both.length > 1 && !both[0].querySelector(".obeya-num") && !!both[both.length - 1].querySelector(".obeya-num"));
});

scenario("a search that cannot be read says so, never nothing found", async (p, check) => {
  await p.drawn();
  const none = await p.search("zzqx");
  check("a search with no hits says nothing was found", none.length === 0 && /^Nothing found for/.test(p.d.querySelector("#obeya-results .obeya-res-none")?.textContent || ""));
  await p.goto("/", "search-unread");
  const down = await p.search("track"), line = p.all("#obeya-results p");
  check("one plain line in place of the hits", down.length === 0 && line.length === 1 && line[0].textContent === "Search cannot be read just now.");
  check("not that nothing was found", !/Nothing found/.test(p.d.getElementById("obeya-results").textContent));
  for (const where of ["chats", "tickets"]) {
    await p.goto("/?list=search&in=" + where + "&q=track", "search-unread");
    const said = await p.until(() => p.d.getElementById("obeya-list").open && p.d.querySelector("#obeya-list-body .obeya-list-none")?.textContent === "Search cannot be read just now.");
    check("the list of a search " + (where === "chats" ? "in one's chats" : "in tickets") + " says so too, not that nothing matches", !!said && !p.all("#obeya-list-body tbody tr").length);
  }
});

scenario("a hit names who said it: the person, the helper by name, or a note", async (p, check) => {
  await p.press("#obeya-chats .obeya-row", "Dark mode");
  const bot = (await p.until(() => /Dark mode/.test(p.d.getElementById("obeya-topic").textContent) && p.d.querySelector(".obeya-cw-bot")?.textContent)) || "";
  const me = "@" + p.d.body.dataset.obeyaLogin, where = (hs) => hs.filter((h) => !h.querySelector(".obeya-num")).map((h) => h.querySelector(".obeya-where")?.textContent || "");
  const mine = where(await p.search("dark")), helper = where(await p.search("track")), notes = where(await p.search("filed"));
  check("the person's own line by their login", mine.some((w) => w.startsWith(me + " in Dark mode") || w.startsWith(me + " in #421 Dark mode")));
  check("the helper's line by the helper's name", !!bot && helper.length > 0 && helper.every((w) => w.startsWith(bot + " in ")));
  check("a note's line as a note", notes.length > 0 && notes.every((w) => w.startsWith("a note in ")));
  check("no line is the helper's by default", !mine.concat(helper, notes).some((w) => w.startsWith("Helper ")));
  await p.goto("/?list=search&in=chats&q=dark");
  const from = await p.until(() => { const rs = p.all("#obeya-list-body tbody tr"); return p.d.getElementById("obeya-list").open && rs.length ? rs.map((r) => r.cells[1].textContent) : null; });
  check("the list says the same, From", !!from && from.includes(me) && !from.includes("Helper"));
});

// The page is told when industry's stream is out of reach (OB-68): the note
// a refused stream shows, with the reason, within the server's first wait,
// and until events flow again. A passing note shows over it and gives way
// to it again, so its going is the stream coming back.
designed("industry's stream out of reach shows the page is not live, until it is back", "not built yet", async (p, check) => {
  const reason = "Live updates cannot be reached; trying again.";
  const said = "Asked for a blueprint for 1 ticket of epic #447. 1 is on hold.";
  const note = () => p.all(".obeya-toast").find((t) => !t.hidden && t.textContent === reason);
  const start = Date.now();
  await p.goto("/t/447", "stream-lost");
  const drawn = Date.now();
  const shown = await p.until(note);
  check("the page says it is not live, with the reason, within the first wait", !!shown && Date.now() - drawn < REACH.backoff);
  await p.press("#obeya-presses .obeya-btn", "Ask for a blueprint");
  check("a passing note shows over it", !!await toastSays(p, said));
  check("and gives way to the reason again, while industry is still out of reach", !!await p.until(note) && Date.now() - start < REACH.out);
  const gone = await p.until(() => !note(), REACH.out + DEADLINE);
  check("it clears by itself once industry is back", gone);
  check("and not before", Date.now() - start >= REACH.out);
  await p.goto("/");
  await p.wait(REACH.backoff);
  check("a page whose stream is live says nothing of it", !note());
});

designed("removing and clearing reach the search too", "not built yet", async (p, check) => {
  await p.press("#obeya-chats .obeya-row", "Dark mode");
  await p.until(() => /Dark mode/.test(p.d.getElementById("obeya-topic").textContent));
  check("found before", (await p.search("track")).length > 0);
  await p.press(".obeya-act", "Remove chat");
  check("the question says it is not in a logbook", !!await p.find("#obeya-confirm p", "not part of"));
  await p.press("#obeya-confirm[open] .obeya-btn.obeya-danger");
  await p.until(() => !p.d.getElementById("obeya-confirm").open && !p.byText("#obeya-chats .obeya-row", "Dark mode"));
  check("gone from search after", (await p.search("track")).length === 0);
  await p.press("#obeya-user");
  await p.press(".obeya-up-item", "Clear my history");
  await p.press("#obeya-confirm[open] .obeya-btn.obeya-danger");
  check("history cleared", await p.until(() => p.all("#obeya-chats .obeya-row").length <= 1));
});

// A removal that could not reach the copy of the store is done all the same,
// and the person hears of the copy and its last day. Nobody says it a second
// time, so it stays until it is closed.
const COPY_MAY = (what) => " A safety copy may still hold " + what + " until 25 January.";
const kept = (p) => p.all(".obeya-toast").find((t) => !t.hidden && t.querySelector("button"));
const keptSays = (p, text) => p.until(() => kept(p)?.firstChild.textContent === text);

designed("what a person removes says until when a copy may hold it", "not built yet", async (p, check) => {
  await p.goto("/", "copy-kept");
  await p.press("#obeya-chats .obeya-row", "Dark mode");
  await p.until(() => /Dark mode/.test(p.d.getElementById("obeya-topic").textContent));
  await p.press(".obeya-act", "Remove chat");
  await p.press("#obeya-confirm[open] .obeya-btn.obeya-danger");
  check("the chat is removed", !!await keptSays(p, "The chat is removed." + COPY_MAY("it")));
  await p.wait(7000);
  check("it stays longer than a passing note", !!kept(p));
  await p.press(".obeya-toast-act", "Close");
  check("until it is closed", await p.until(() => !kept(p)));
  await p.press("#obeya-user");
  await p.press(".obeya-up-item", "Clear my history");
  await p.press("#obeya-confirm[open] .obeya-btn.obeya-danger");
  check("the chats are removed", !!await keptSays(p, "Your chats in acme-web are removed." + COPY_MAY("them")));
  await p.press("#obeya-user");
  await p.press(".obeya-up-item", "Clear my history");
  await p.press("#obeya-confirm[open] .obeya-btn.obeya-danger");
  check("a second clearing finds none", !!await keptSays(p, "You have no chats to clear here." + COPY_MAY("some of yours")));
  await p.goto("/?view=commands", "copy-kept");
  await p.press(".obeya-cmd-row .obeya-btn", "Share");
  await p.press(".obeya-cmd-row .obeya-btn", "Stop sharing");
  check("a sharing that ended", !!await keptSays(p, "The command is no longer shared." + COPY_MAY("it")));
  // Outside the open sheet nothing could press it.
  const sheet = p.d.getElementById("obeya-sheet"), before = p.d.activeElement;
  check("it stands in the open sheet, and the keyboard stays where it pressed", sheet.contains(kept(p)) && /Share/.test(before.textContent));
  kept(p).querySelector("button").focus();
  await p.press(".obeya-toast-act", "Close");
  check("closed, the keyboard is back there", await p.until(() => !kept(p)) && p.d.activeElement === before);
  await p.press(".obeya-cmd-row .obeya-btn", "Delete");
  check("a command that is removed", !!await keptSays(p, "The command is removed." + COPY_MAY("it")));
  await p.press(".obeya-sheet-foot button, #obeya-sheet .obeya-close");
  check("the sheet closes and the note stays, on the page", await p.until(() => !sheet.open) && !!kept(p) && !sheet.contains(kept(p)));
  await p.goto("/", "chat-gone");
  await p.press("#obeya-chats .obeya-row", "Dark mode");
  await p.until(() => /Dark mode/.test(p.d.getElementById("obeya-topic").textContent));
  await p.press(".obeya-act", "Remove chat");
  await p.press("#obeya-confirm[open] .obeya-btn.obeya-danger");
  check("one that is gone already is not said to be removed", !!await keptSays(p, "This chat is not here." + COPY_MAY("something of yours")));
  await p.goto("/?view=commands", "copy-late");
  await p.press(".obeya-cmd-row .obeya-btn", "Delete");
  check("no day that is past", !!await keptSays(p, "The command is removed. A safety copy may still hold it."));
});

designed("an empty list says that older chats no longer open, once there is no chat at all", "not built yet", async (p, check) => {
  const said = () => p.byText("#obeya-chats .obeya-empty", "no longer open");
  await p.drawn();
  check("not beside chats", !said());
  await p.goto("/", "older-chats");
  await p.drawn();
  check("it is no aside", said()?.classList.contains("obeya-told"));
  check("the day has its year", said()?.textContent === "Chats from before 26 December 2026 no longer open by themselves. If you miss some, ask whoever runs Obeya.");
});

// ---- The tour ----
// Obeya's documentation in the page: a part per part of the page, opened
// once on a first sign-in and again from the account menu. Every step must
// point at something on the page, so a part that moves or goes away fails
// here until the tour says so.

designed("the tour opens once, on a first sign-in", "not built yet", async (p, check) => {
  await p.drawn();
  // A tour offered again would open late: the prototype opens it LAG.short
  // after it loads, by a timer set before this wait's, so the read waits
  // that long once the page has nothing out.
  await p.quiet();
  await p.wait(LAG.short);
  check("a person who has had it does not get it again", !p.d.getElementById("obeya-tour").open);
  await p.goto("/", "first-sign-in");
  const tour = p.d.getElementById("obeya-tour");
  check("a first sign-in opens it", await p.until(() => tour.open));
  check("it starts by saying what Obeya is", !!await p.find("#obeya-tour h2", "A tour of Obeya"));
  check("it can be left at once", !!p.byText("#obeya-tour .obeya-tour-foot button", "Not now"));
  check("the address is the page's", p.route() === "/");
  await p.press("#obeya-tour .obeya-tour-foot button", "Not now");
  check("Not now closes it", await p.until(() => !tour.open));
  await p.press("#obeya-user");
  check("the account menu offers it again", !!await p.find(".obeya-up-item", "Take the tour"));
});

designed("the tour shows each part and leaves the page as it was", "not built yet", async (p, check) => {
  await p.drawn();
  await p.press("#obeya-user");
  await p.press(".obeya-up-item", "Take the tour");
  const tour = p.d.getElementById("obeya-tour");
  check("it opens from the account menu", await p.until(() => tour.open));
  const names = p.all("#obeya-tour .obeya-tour-parts button").map((b) => b.textContent);
  for (const part of ["Chats", "Your list", "Tasks", "Milestones", "Pinned chats", "Search", "Your account"]) check("a part for " + part, names.includes(part));
  // A menu is open while its button says so, on both pages.
  const menuOpen = () => p.all(".obeya-nav-btn").some((b) => b.getAttribute("aria-expanded") === "true");
  const seen = [];
  for (let i = 0; i < 40 && tour.open; i++) {
    const points = await p.until(() => tour.dataset.obeyaPoints !== "no" && tour.dataset.obeyaPoints);
    const step = tour.dataset.obeyaStep, title = p.d.getElementById("obeya-tour-title").textContent;
    seen.push(step);
    check("\"" + title + "\" points at a part on the page", !!points);
    check("\"" + title + "\" leaves the address alone", p.route() === "/");
    if (step.startsWith("milestones-") && step !== "milestones-1") check("\"" + title + "\" shows the board", p.d.getElementById("obeya-sheet").open && !!p.d.querySelector("#obeya-sheet .obeya-board-cols"));
    if (step.startsWith("tasks-") || step === "milestones-1" || step.startsWith("pins-")) check("\"" + title + "\" opens its menu", await p.until(menuOpen));
    await p.press("#obeya-tour .obeya-tour-foot .obeya-primary");
  }
  check("every part is shown", ["start", "chats", "side", "tasks", "milestones", "pins", "search", "account"].every((k) => seen.some((s) => s.startsWith(k + "-"))));
  check("Done closes it", await p.until(() => !tour.open));
  check("and what it opened is closed again", await p.until(() => !p.d.getElementById("obeya-sheet").open && !menuOpen()));
  check("the address is as it was", p.route() === "/");
});

designed("the tour's card has a way out at its top right", "not built yet", async (p, check) => {
  await p.drawn();
  await p.press("#obeya-user");
  await p.press(".obeya-up-item", "Take the tour");
  const tour = p.d.getElementById("obeya-tour");
  await p.until(() => tour.open);
  await p.press("#obeya-tour .obeya-tour-foot .obeya-primary");
  const x = await p.one("#obeya-tour .obeya-tour-card > button.obeya-tour-x");
  check("a close button, named for what it does", !!x && x.getAttribute("aria-label") === "Leave the tour" && x.type === "button" && x.tabIndex === 0);
  x.click();
  check("it ends the tour, as Leave the tour does", await p.until(() => !tour.open));
  check("the address is as it was", p.route() === "/");
});

designed("a part of the tour is one press away", "not built yet", async (p, check) => {
  await p.drawn();
  await p.press("#obeya-user");
  await p.press(".obeya-up-item", "Take the tour");
  const tour = p.d.getElementById("obeya-tour");
  await p.press("#obeya-tour .obeya-tour-parts button", "Milestones");
  check("a part opens at its first step", await p.until(() => tour.dataset.obeyaStep === "milestones-1"));
  check("its step is marked", p.byText("#obeya-tour .obeya-tour-parts button", "Milestones").getAttribute("aria-current") === "step");
  await p.press("#obeya-tour .obeya-tour-foot .obeya-btn", "Back");
  check("Back goes to the part before", await p.until(() => tour.dataset.obeyaStep === "tasks-1"));
  tour.dispatchEvent(new p.w.Event("cancel", { cancelable: true }));
  check("Escape leaves it", await p.until(() => !tour.open));
  check("the menu it opened is closed", await p.until(() => !p.all(".obeya-nav-btn").some((b) => b.getAttribute("aria-expanded") === "true")));
});

// ---- Addresses ----
// The address always names the view on screen: a copied link, a reload or
// the back button lands on the same view.

designed("every view has an address", "not built yet", async (p, check) => {
  await p.drawn();
  const at = (route) => p.until(() => p.route() === route);
  check("a new chat is the base", p.route() === "/");
  await p.press("#obeya-attn .obeya-row", "#431");
  check("a ticket's chat is named by the ticket", await at("/t/431"));
  await p.press(".obeya-topic-open");
  check("the ticket view over it", await at("/t/431?view=ticket"));
  await p.press("#obeya-sheet .obeya-close");
  check("closing the view takes it out", await at("/t/431"));
  p.d.getElementById("obeya-milestones").click();
  const ms = await p.find("#obeya-mega .obeya-btn", "Open the Milestones view");
  check("a mega menu has no address", p.route() === "/t/431");
  ms.click();
  check("the board", await at("/t/431?view=milestones"));
  await p.press("#obeya-sheet .obeya-btn.obeya-auto");
  check("a proposed plan", await at("/t/431?view=milestones&plan=auto"));
  p.d.querySelector("#obeya-sheet .obeya-close").click();
  await at("/t/431");
  await p.say("/commands");
  check("the commands", await at("/t/431?view=commands"));
  await p.press("#obeya-sheet .obeya-close");
  await at("/t/431");
  p.d.getElementById("obeya-tasks-btn").click();
  await p.press("#obeya-mega .obeya-btn", "View all tasks");
  check("a list, with its order", await at("/t/431?list=tasks&sort=stage&dir=asc"));
  await p.press("#obeya-list-body th button", "Ticket");
  await at("/t/431?list=tasks&sort=title&dir=asc");
  const f = p.d.getElementById("obeya-list-filter");
  f.value = "wizard"; f.dispatchEvent(new p.w.Event("input"));
  check("sorting and filtering are in it", await at("/t/431?list=tasks&sort=title&dir=asc&filter=wizard"));
  p.d.getElementById("obeya-list-close").click();
  await p.until(() => !p.d.getElementById("obeya-list").open);
  const hits = await p.search("track");
  check("search words", p.route() === "/t/431?q=track");
  const hit = hits.find((h) => /Dark mode/.test(h.textContent));
  hit.click();
  check("a line a search hit opened", await p.until(() => /^\/t\/421#m-\d+$/.test(p.route()) && !!p.d.querySelector(".obeya-found")));
  await p.press("#obeya-chats .obeya-row", "Search box for tickets");
  check("a chat of one's own, by its id", await at("/c/sb9x4tk3q"));
  await p.search("slow");
  check("search words again", p.route() === "/c/sb9x4tk3q?q=slow");
  p.d.getElementById("obeya-stream").click();
  check("folded results take the words out", await at("/c/sb9x4tk3q"));
  p.d.getElementById("obeya-newchat").click();
  check("a new chat is the base again", await at("/"));
  await p.say("Where do the release notes go?");
  check("a new chat is named by its id once it has words", await p.until(() => /^\/c\/(?=[2-9]*[a-z])[abcdefghjkmnpqrstuvwxyz23456789]{9}$/.test(p.route())));
  p.d.getElementById("obeya-tasks-btn").click();
  await p.press("#obeya-mega .obeya-btn", "Anchor");
  const kept = (s) => { try { return Object.keys(s); } catch (_) { return []; } };
  check("nothing of a view is kept in the browser", [...kept(p.w.localStorage), ...kept(p.w.sessionStorage)].every((k) => /draft/i.test(k)));
});

designed("a reload lands on the same view", "not built yet", async (p, check) => {
  await p.drawn();
  // Opens a fresh page at `route`, and waits until `shows` holds and the address is `want`.
  const at = async (route, shows, want = route) => { await p.goto(route); return p.until(() => p.route() === want && shows()); };
  check("a ticket's view", await at("/t/431?view=ticket",
    () => p.d.getElementById("obeya-sheet").open && !!p.byText("#obeya-sheet .obeya-sheet-sec h3", "Comments") && /#431/.test(p.d.querySelector("#obeya-topic").textContent)));
  check("an epic's chat, by its chat id, keeps one address", await at("/c/dk4m6de2h", () => /Dark mode/.test(p.d.querySelector("#obeya-topic .obeya-topic-title").textContent), "/t/421"));
  check("a line in a chat", await at("/t/427#m-3", () => /at least 5 hours/.test(p.d.querySelector(".obeya-found").textContent)));
  check("the board with a plan proposed", await at("/?view=milestones&plan=auto", () => !!p.byText("#obeya-sheet .obeya-plan-banner", "Nothing is saved until you apply")));
  check("the commands", await at("/?view=commands", () => !!p.byText(".obeya-cmd-row", "/check")));
  check("a list, sorted and filtered", await at("/?list=stage&stage=review&sort=title&dir=desc&filter=dark",
    () => p.d.getElementById("obeya-list").open && p.all("#obeya-list-body tbody tr").length === 1 && /Charts read in dark/.test(p.d.getElementById("obeya-list-body").textContent)));
  const list = (route, title) => at(route, () => p.d.getElementById("obeya-list").open
    && p.d.getElementById("obeya-list-title").textContent.includes(title) && p.all("#obeya-list-body tbody tr").length > 0);
  check("a release's tickets", await list("/?list=release&release=next&sort=n&dir=asc", "0.9"));
  check("every chat", await list("/?list=chats&sort=at&dir=asc", "All chats"));
  check("tickets one opened", await list("/?list=recent&sort=t&dir=desc", "Tickets you opened"));
  check("what needs one", await list("/?list=needs&sort=at&dir=desc", "Needs you"));
  check("everything a search found in one's chats", await list("/?list=search&in=chats&sort=at&dir=asc&q=track", "in your chats"));
  await p.goto("/?list=search&q=track");
  check("a search's list names one's chats first", await p.until(() => p.d.getElementById("obeya-list").open && p.d.getElementById("obeya-list-title").textContent.includes("in your chats")));
  check("search results", await at("/?q=slow", () => p.all("#obeya-results .obeya-hit").some((h) => /Faster first load/.test(h.textContent))));
  check("a chat that is not here says so", await at("/c/zzzzzzzz2", () => /This chat is not here/.test(p.d.getElementById("obeya-stream").textContent)));
  check("unknown keys drop out", await at("/t/431?view=nothing&x=1", () => true, "/t/431"));
  await p.goto("/");
  await p.press("#obeya-chats .obeya-row", "Weekly report by email");
  (await p.until(() => /Weekly report by email/.test(p.d.getElementById("obeya-topic").textContent) && p.d.querySelector(".obeya-topic-open"))).click();
  const before = await p.until(() => p.route() === "/c/wk7r3p2tm?view=ticket" && p.d.getElementById("obeya-sheet").open && p.route());
  await p.reload();
  check("a view reached by clicking survives a reload", before === "/c/wk7r3p2tm?view=ticket" && await p.until(() => p.route() === before && p.d.getElementById("obeya-sheet").open && /Weekly report by email/.test(p.d.getElementById("obeya-sheet").textContent)));
});

designed("back and forward go between views", "not built yet", async (p, check) => {
  const sheet = () => p.d.getElementById("obeya-sheet");
  await p.press("#obeya-attn .obeya-row", "#431");
  await p.press(".obeya-topic-open");
  await p.until(() => p.route() === "/t/431?view=ticket" && sheet().open);
  p.back();
  check("back closes the view", await p.until(() => p.route() === "/t/431" && !sheet().open));
  p.back();
  check("back again returns to the new chat", await p.until(() => p.route() === "/" && !!p.d.querySelector("#obeya-stream .obeya-hello")));
  p.forward();
  check("forward goes to the ticket's chat", await p.until(() => p.route() === "/t/431" && /#431/.test(p.d.querySelector("#obeya-topic").textContent)));
  p.forward();
  check("and to its view", await p.until(() => p.route() === "/t/431?view=ticket" && sheet().open));
  await p.press("#obeya-sheet .obeya-close");
  await p.until(() => p.route() === "/t/431" && !sheet().open);
  p.d.getElementById("obeya-pins-btn").click();
  await p.press("#obeya-mega .obeya-btn", "View all chats");
  check("a list opened", await p.until(() => p.route().startsWith("/t/431?list=chats") && p.d.getElementById("obeya-list").open));
  p.back();
  check("back closes the list", await p.until(() => p.route() === "/t/431" && !p.d.getElementById("obeya-list").open));
});

// ---- A plugin's skills shape the chat (D14) ----

designed("a turn a plugin shapes shows the whole text of every press, with the plugin's name", "not built yet", async (p, check) => {
  await p.goto("/", "plugin");
  await p.say("Add a print button to each ticket");
  const said = await p.find(".obeya-say.obeya-bot .obeya-msg", "piece of work");
  check("a link in its answer is shown as the text written, not as a link", !!said && said.textContent.includes("[the spec guide](https://example.org/spec-guide)") && !said.querySelector("a[href^='http']"));
  const head = await p.one(".obeya-draft .obeya-draft-head");
  check("the draft's head says what shaped it", !!head && /· Shaped with Spec interview$/.test(head.textContent.trim()));
  check("and the draft shows its whole text, as before", !!p.byText(".obeya-draft-body", "print button") && !!p.byText(".obeya-draft .obeya-btn.obeya-primary", "File the ticket"));
  await p.goto("/t/444", "plugin");
  await p.find(".obeya-say.obeya-bot .obeya-msg", "#444");
  const point = "An empty list should say what to do next";
  await p.say(point);
  await p.reply(point);
  const adds = await p.one(".obeya-adds");
  check("the point shows whole beside Add to the ticket, with the plugin's name", !!adds && adds.querySelector(".obeya-shaped")?.textContent === "Shaped with Spec interview"
    && adds.querySelector("blockquote")?.textContent === point + "." && !!p.byText(".obeya-choice", "Add to the ticket"));
  const hold = "Hold it: the empty states wait on the new copy";
  await p.say(hold);
  const no = await p.reply(hold);
  check("a hold's reason, posted in one press, is not offered, and the helper says why", answerText(no) === "Holding #444 would post its reason on the ticket in one press, without saying it was shaped with Spec interview, so it is not offered here. Hold it from the actions under the box, with a reason of your own.");
  check("and no hold press is offered", !p.all(".obeya-choice").some((b) => /^Hold/.test(b.textContent.trim())));
  // A change to the text: its card's head names the plugin, over the whole text.
  await p.goto("/t/443", "plugin");
  await p.find(".obeya-say.obeya-bot .obeya-msg", "#443");
  await askChange(p, "Change it so the page also says when they asked");
  const edit = await p.one(".obeya-edit .obeya-edit-head");
  check("the change card's head says what shaped it", !!edit && edit.textContent === "Proposed change to #443 · not changed yet · Shaped with Spec interview");
  // The millwright's question: an answer is one of its own choices, word for word.
  await p.goto("/t/418", "plugin");
  await p.find(".obeya-say.obeya-bot .obeya-msg", "Rate limits need one decision");
  const offered = await p.until(() => { const l = p.all(".obeya-choice").map((b) => b.textContent.trim()); return l.includes("Per internet address") ? l : null; });
  check("#418's opening offers its question's exact choices", !!offered && offered.includes("Per account") && offered.includes("Per internet address"));
});

designed("a draft a plugin shaped is filed from its card, where its whole text shows", "not built yet", async (p, check) => {
  await p.goto("/", "plugin");
  await p.say("Add a print button to each ticket");
  await p.find(".obeya-draft .obeya-btn.obeya-primary", "File the ticket");
  await p.press(".obeya-topic-open");
  const foot = await p.until(() => { const f = p.d.querySelector("#obeya-sheet .obeya-sheet-foot"); return f && /draft/.test(f.textContent) ? f : null; });
  check("its ticket view says it is filed from its card", !!foot && foot.textContent.includes("Not filed yet. Only @alice sees this draft. Shaped with Spec interview, so it is filed from its card in the chat."));
  check("and offers no File press there", !!foot && !foot.querySelector(".obeya-primary") && !!p.byText("#obeya-sheet .obeya-btn", "Change it in the chat"));
});

// ---- A stage Obeya does not know (D28), a plugin's phase (D32) ----
// A plugin may add phases to a ticket's flow. Industry sends each as the kind
// phase with its label, tehas:p-audit-review. The ticket is kept and shown,
// under Other, its stage named without tehas's prefix, and it is frozen, as
// the factory is working on it.

/** The Tasks menu's columns, once they are drawn: each one's name and its rows' text. */
async function taskCols(p) {
  p.d.getElementById("obeya-tasks-btn").click();
  return p.until(() => {
    const cs = p.all("#obeya-mega .obeya-mega-col").filter((c) => c.querySelector(".obeya-col-head b"));
    return cs.length >= 7 ? cs.map((c) => ({ c, name: c.querySelector(".obeya-col-head b").textContent, rows: [...c.querySelectorAll(".obeya-mega-row")].map((r) => r.textContent) })) : null;
  });
}

designed("a ticket in a stage Obeya does not know is kept and shown under Other", "not built yet", async (p, check) => {
  await p.goto("/");
  const plain = await taskCols(p);
  check("with no such ticket, Tasks has no Other", !!plain && plain.length === 7 && !plain.some((x) => x.name === "Other"));
  await p.goto("/", "plugin");
  const cs = await taskCols(p);
  const other = cs && cs.find((x) => x.name === "Other");
  check("a plugin's phase shows under Other, last", !!other && cs.length === 8 && cs[7] === other && other.c.classList.contains("obeya-s-other"));
  check("#457 is listed there, with its stage's word as it came", !!other && other.rows.length === 1 && other.rows[0].includes("#457") && other.rows[0].includes("Faster first load of the console") && other.rows[0].includes("audit-review") && !other.rows[0].includes("tehas:p-"));
  await p.press("#obeya-mega .obeya-btn", "View all tasks");
  const row = await p.until(() => p.d.getElementById("obeya-list").open && p.all("#obeya-list-body tbody tr").find((r) => (r.cells[0]?.textContent || "").trim() === "#457"));
  check("All tasks lists it, its stage named by the word", !!row && row.cells[2].textContent.trim() === "audit-review");
  p.d.getElementById("obeya-list-close").click();
  await p.until(() => !p.d.getElementById("obeya-list").open);
  await openBoard(p);
  const card = await p.until(() => cardOf(p, 457));
  check("its card stays on the board, saying where it stands", !!card && card.querySelector(".obeya-bc-state")?.textContent === "at audit-review");
  check("and it is frozen, as its own work is under way", !!card && card.querySelector(".obeya-bc-frozen")?.textContent.trim() === "Frozen while built");
});

// ---- An answer by a plugin (D34) ----
// From 2.1 a plugin may answer a question as the factory's bot. Its answer
// reaches the logbook with fields Obeya does not read; it is drawn by its
// text, by the bot's account, and never as the person's own press, so the
// question's presses stay open to the person.

designed("an answer by a plugin is drawn by its text, and the question stays open to the person", "not built yet", async (p, check) => {
  await p.goto("/t/418", "plugin");
  const ev = await p.until(() => p.all("#obeya-log .obeya-log-tl > .obeya-log-ev").find((e) => /Per account\./.test(e.querySelector(".obeya-log-ev-text")?.textContent || "")));
  const who = ev && ev.querySelector(".obeya-log-ev-head b")?.textContent;
  check("the plugin's answer is in the logbook by its text, by the factory's account", who === "tehas");
  check("never as the person's own", !!ev && !/alice|\byou\b/i.test(ev.querySelector(".obeya-log-ev-head").textContent));
  const offered = await p.until(() => { const l = ["Per account", "Per internet address"].map((t) => p.all(".obeya-choice").find((b) => b.textContent.trim() === t)); return l.every(Boolean) ? l : null; });
  check("the question's answers stay open to the person, none sent", !!offered && offered.every((b) => !b.disabled));
});

// ---- A chat line of a kind Obeya does not know (D31) ----
// From 2.1 a plugin's line may carry blocks the page draws with its own
// parts. Until then, and for any kind or field it does not know, a line is
// drawn as its text, which is its whole fallback, and the page goes on.

designed("a chat line of an unknown kind, with blocks, is drawn as its text", "not built yet", async (p, check) => {
  await p.goto("/c/dvedat2s9");
  const said = "Open tickets by stage: 3 in line, 2 being built, 2 in review.";
  const turn = await p.find("#obeya-stream .obeya-say.obeya-bot", said);
  check("the line is drawn as a turn of the helper's, its text as it is", !!turn && turn.querySelector(".obeya-md")?.textContent.trim() === said);
  check("nothing of its blocks is drawn", !!turn && !turn.querySelector("table"));
  check("the chat's other lines are drawn around it", p.all("#obeya-stream .obeya-msg").length === 3 && !!p.byText("#obeya-stream .obeya-bot", "Not yet."));
});

// ---- A blueprint's question (D16, D26) ----
// The planner's question offers its answers: one is sent by its word and
// posts nothing, and the other stays on and replaces it while it waits.
// Reply to the planner posts the person's own words. A press waits for the
// factory's next look, and is not made or offered again meanwhile.

/** The reply form under the press, filled with `words` and sent. */
async function sendReply(p, words) {
  const dlg = p.d.getElementById("obeya-confirm");
  await p.press("#obeya-presses .obeya-btn", "Reply to the planner");
  const form = await p.until(() => dlg.open && dlg.querySelector("form.obeya-reply-form"));
  const area = form && form.querySelector("textarea");
  if (!area) return null;
  area.value = words;
  area.dispatchEvent(new p.w.Event("input", { bubbles: true }));
  [...form.querySelectorAll("button[type=submit]")].find((b) => b.textContent === "Send the reply")?.click();
  await p.until(() => !dlg.open);
  return form;
}

designed("a press waiting for the factory reads as sent, and is not made or offered again", "not built yet", async (p, check) => {
  await p.goto("/t/443", "blueprint");
  await p.find(".obeya-say.obeya-bot .obeya-msg", "#443");
  const end = await p.find("#obeya-presses .obeya-btn", "End this planning session");
  check("the question's answers and Reply to the planner are presses under the box", !!end && !!p.byText("#obeya-presses .obeya-btn", "Update this issue")
    && !!p.byText("#obeya-presses .obeya-btn", "Reply to the planner"));
  // The strip: the blueprint waits on the person, and nothing is paused.
  const cur = p.d.querySelector("#obeya-progress .obeya-line .obeya-sn.obeya-wait, #obeya-progress .obeya-line .obeya-sn.obeya-now, #obeya-progress .obeya-line .obeya-sn.obeya-stop");
  check("the strip's current stage is Blueprint, waiting on the person (" + (cur ? cur.textContent : "") + ")", !!cur && cur.classList.contains("obeya-wait")
    && cur.querySelector("b")?.textContent === "Blueprint" && cur.querySelector("small")?.textContent === "waits on @alice");
  check("and nothing reads as paused", !p.all("#obeya-progress .obeya-sn b").some((b) => /paused/.test(b.textContent)));
  await p.press("#obeya-presses .obeya-btn", "End this planning session");
  check("the thread notes the answer", !!await p.find(".obeya-note", "answered End this planning session on #443"));
  const waits = (n) => /is sent\. The factory acts on it at its next look\.$/.test(n.textContent);
  check("and says once, quietly, what was sent and that the factory acts at its next look", await p.until(() => p.all(".obeya-note").filter(waits).length === 1)
    && p.all(".obeya-note").find(waits)?.textContent === "The answer “End this planning session” is sent. The factory acts on it at its next look.");
  const sent = await p.find("#obeya-presses .obeya-btn", "Sent, waiting for the factory");
  check("its own button reads that it is sent, and is off", !!sent && sent.disabled);
  const row = p.all("#obeya-presses .obeya-btn").map((b) => b.textContent.trim());
  const at = (t) => row.findIndex((x) => x.startsWith(t));
  check("the row keeps Reply to the planner after the sent press, with no Approve (" + row.join(" / ") + ")", at("Sent, waiting") >= 0 && at("Reply to the planner") > at("Sent, waiting")
    && !row.includes("Approve"));
  const other = p.byText("#obeya-presses .obeya-btn", "Update this issue");
  check("the other answer stays on", !!other && !other.disabled);
  await p.press(".obeya-topic-open");
  const there = await p.find("#obeya-sheet .obeya-sheet-pin .obeya-btn", "Sent, waiting for the factory");
  check("so does its button in the ticket view", !!there && there.disabled);
  p.d.querySelector("#obeya-sheet .obeya-close")?.click();
  await p.until(() => !p.d.getElementById("obeya-sheet").open);
  const ask = "Please end the planning session";
  await p.say(ask);
  const said = answerText(await p.reply(ask));
  check("the helper says it is sent already (" + said + ")", said === "The answer “End this planning session” is sent. The factory acts on it at its next look.");
  check("and offers it no more", !p.all(".obeya-choice").some((b) => b.textContent === "End this planning session"));
  // A reply sent long ago and not acted on: said plainly, and on again.
  await p.goto("/t/443", "blueprint-stale");
  const stale = await p.find(".obeya-pending", "has not acted on");
  check("a stale press says the factory has not acted on it yet", !!stale && stale.textContent === "The factory has not acted on your reply to the planner yet. It can be sent again.");
  const again = await p.find("#obeya-presses .obeya-btn", "Reply to the planner");
  check("and it may be pressed again", !!again && !again.disabled);
});

designed("a refused reply keeps the person's words and the form open", "not built yet", async (p, check) => {
  await p.goto("/t/443", "blueprint");
  await p.find(".obeya-say.obeya-bot .obeya-msg", "#443");
  const dlg = p.d.getElementById("obeya-confirm");
  await p.press("#obeya-presses .obeya-btn", "Reply to the planner");
  const form = await p.until(() => dlg.open && dlg.querySelector("form.obeya-reply-form"));
  const area = form && form.querySelector("textarea");
  const go = form && [...form.querySelectorAll("button[type=submit]")].find((b) => b.textContent === "Send the reply");
  if (!area || !go) return check("the reply form opens", false);
  // Longer than a reply may be, as a paste past the field's limit would be.
  const long = "Show nothing for the factory. " + "x".repeat(4000);
  area.value = long;
  area.dispatchEvent(new p.w.Event("input", { bubbles: true }));
  go.click();
  const why = await p.until(() => { const w = form.querySelector(".obeya-reply-said"); return w && w.textContent ? w : null; });
  check("the refusal shows in the form (" + (why ? why.textContent : "") + ")", !!why && why.textContent === "A reply to the planner is 1 to 4000 characters.");
  check("the form stays open, with the words as they were", dlg.open && area.value === long);
  check("and Send is on again", await p.until(() => !go.disabled && go.getAttribute("aria-busy") !== "true" && go.textContent === "Send the reply"));
  check("nothing was sent", !p.byText(".obeya-note", "replied to the planner"));
  area.value = "Show nothing for the factory.";
  area.dispatchEvent(new p.w.Event("input", { bubbles: true }));
  go.click();
  check("shortened, it is sent and the form closes", await p.until(() => !dlg.open) && !!await p.find(".obeya-note", "replied to the planner on #443"));
});

designed("End this planning session is sent as the answer and posts no comment", "not built yet", async (p, check) => {
  await p.goto("/t/443?view=ticket", "blueprint");
  const comments = () => p.all("#obeya-sheet .obeya-comment");
  const first = await p.until(() => (comments().length ? comments() : null));
  check("the question is the factory's comment, its answers in plain words with no box", !!first && first.length === 1 && /End this planning session/.test(first[0].textContent)
    && /Update this issue/.test(first[0].textContent) && !/\[[ x]\]/.test(first[0].textContent));
  const before = first ? first[0].textContent : "";
  await p.press("#obeya-sheet .obeya-sheet-pin .obeya-btn", "End this planning session");
  check("a press there closes the view", await p.until(() => !p.d.getElementById("obeya-sheet").open));
  check("the chat notes the answer", !!await p.find(".obeya-note", "answered End this planning session on #443"));
  await p.press(".obeya-topic-open");
  const after = await p.until(() => (comments().length ? comments() : null));
  check("the question's comment is as it was", !!after && after[0].textContent === before);
  check("and no comment was posted", !!after && after.length === 1 && !/answered/.test(after[0].textContent));
  p.d.querySelector("#obeya-sheet .obeya-close")?.click();
  await p.until(() => !p.d.getElementById("obeya-sheet").open);
});

designed("the other answer stays on while one waits, and replaces it", "not built yet", async (p, check) => {
  await p.goto("/t/443", "blueprint");
  await p.find(".obeya-say.obeya-bot .obeya-msg", "#443");
  await p.press("#obeya-presses .obeya-btn", "End this planning session");
  await p.find(".obeya-note", "answered End this planning session on #443");
  const update = await p.until(() => { const b = p.byText("#obeya-presses .obeya-btn", "Update this issue"); return b && !b.disabled ? b : null; });
  check("Update this issue is on while the end of the session waits", !!update);
  await p.press("#obeya-presses .obeya-btn", "Update this issue");
  check("pressed, it is the answer", !!await p.find(".obeya-note", "answered Update this issue on #443"));
  check("and the chat says it waits", !!await p.find(".obeya-note", "The answer “Update this issue” is sent. The factory acts on it at its next look."));
  const end = await p.until(() => { const b = p.byText("#obeya-presses .obeya-btn", "End this planning session"); return b && !b.disabled ? b : null; });
  check("the answer it replaced is on again", !!end);
  const sent = p.all("#obeya-presses .obeya-btn").filter((b) => b.textContent.trim() === "Sent, waiting for the factory");
  check("one answer reads as sent, and is off", sent.length === 1 && sent[0].disabled);
});

designed("Reply to the planner sends the person's words, and only once pressed", "not built yet", async (p, check) => {
  await p.goto("/t/443", "blueprint");
  await p.find(".obeya-say.obeya-bot .obeya-msg", "#443");
  const dlg = p.d.getElementById("obeya-confirm");
  await p.press("#obeya-presses .obeya-btn", "Reply to the planner");
  const form = await p.until(() => dlg.open && dlg.querySelector("form.obeya-reply-form"));
  const area = form && form.querySelector("textarea");
  check("a small form asks for the words, 1 to 4000 characters", !!area && area.required && area.minLength === 1 && area.maxLength === 4000
    && form.querySelector("h2")?.textContent === "Reply to the planner on #443" && p.d.activeElement === area);
  [...dlg.querySelectorAll(".obeya-btn")].find((b) => b.textContent === "Keep it")?.click();
  check("Keep it sends nothing", await p.until(() => !dlg.open) && !p.byText(".obeya-note", "replied to the planner"));
  const words = "Show nothing for a ticket the factory opened";
  await sendReply(p, words);
  check("the thread notes the reply", !!await p.find(".obeya-note", "replied to the planner on #443"));
  check("and that it waits for the factory", !!await p.find(".obeya-note", "Your reply to the planner is sent. The factory acts on it at its next look."));
  const sent = await p.find("#obeya-presses .obeya-btn", "Sent, waiting for the factory");
  check("Reply to the planner reads that it is sent, and is off", !!sent && sent.disabled);
  await p.press(".obeya-topic-open");
  const mine = await p.until(() => p.all("#obeya-sheet .obeya-comment").find((c) => c.textContent.includes(words)));
  check("the words are on the ticket as the person's", !!mine && /alice/.test(mine.querySelector(".obeya-comment-head")?.textContent || ""));
  p.d.querySelector("#obeya-sheet .obeya-close")?.click();
  await p.until(() => !p.d.getElementById("obeya-sheet").open);
});

designed("asked to put the drafted blueprint into the ticket, the helper offers Update this issue", "not built yet", async (p, check) => {
  await p.goto("/t/443", "blueprint");
  await p.find(".obeya-say.obeya-bot .obeya-msg", "#443");
  const ask = "Put the plan into the ticket, please";
  await p.say(ask);
  const said = answerText(await p.reply(ask));
  check("it says the draft is the factory's newest comment (" + said + ")", /newest comment/.test(said) && /Update this issue/.test(said));
  check("never that it is not written, or that nothing is there", !/not written|nothing to carry over|never filed|Ask for a plan/i.test(said));
  check("and offers Update this issue", await p.until(() => p.all(".obeya-choice").some((b) => b.textContent === "Update this issue")));
  check("nothing is sent before the press", !p.byText(".obeya-note", "answered"));
  await p.press(".obeya-choice", "Update this issue");
  check("pressed, it is the answer", !!await p.find(".obeya-note", "answered Update this issue on #443"));
});

designed("while the blueprint session is open, a point goes to the planner, not into the text", "not built yet", async (p, check) => {
  await p.goto("/t/443", "blueprint");
  await p.find(".obeya-say.obeya-bot .obeya-msg", "#443");
  const point = "A ticket the factory opened should show nothing";
  await p.say(point);
  const said = answerText(await p.reply(point));
  check("it says a change to the text reaches only a later blueprint or build (" + said + ")", /reaches only a later blueprint or build/.test(said));
  check("Add to the ticket is not offered", !p.all(".obeya-choice").some((b) => b.textContent.includes("Add to the ticket")));
  const offer = await p.until(() => p.all(".obeya-choice").find((b) => b.textContent === "Reply to the planner: " + point));
  check("Reply to the planner is offered with the person's own words", !!offer);
  check("nothing is sent before the press", !p.byText(".obeya-note", "replied to the planner"));
  await p.press(".obeya-choice", "Reply to the planner: ");
  check("pressed, the words go to the planner", !!await p.find(".obeya-note", "replied to the planner on #443"));
  await p.press(".obeya-topic-open");
  const text = await p.until(() => p.d.querySelector("#obeya-sheet .obeya-sheet-text"));
  check("the ticket's text is as it was", !!text && !/Agreed in the chat/.test(text.textContent) && !text.textContent.includes(point));
  check("and the words are its comment", !!await p.until(() => p.all("#obeya-sheet .obeya-comment").find((c) => c.textContent.includes(point))));
  p.d.querySelector("#obeya-sheet .obeya-close")?.click();
  await p.until(() => !p.d.getElementById("obeya-sheet").open);
});

designed("the turn the person's own reply started is said to be theirs", "not built yet", async (p, check) => {
  await p.goto("/t/443", "blueprint");
  await p.find(".obeya-say.obeya-bot .obeya-msg", "#443");
  await sendReply(p, "Show the factory's name");
  await p.find(".obeya-note", "replied to the planner on #443");
  const chip = await p.until(() => p.all(".obeya-say.obeya-bot .obeya-change").find((x) => /Blueprint/.test(x.textContent)));
  check("the status line names both stages, and the factory's own words (" + (chip ? chip.textContent : "") + ")", !!chip && /^Waits on you\s*→ Blueprint/.test(chip.textContent.trim())
    && chip.querySelector(".obeya-says")?.textContent === "Drawing the blueprint");
  const ask = "Can you stop this turn?";
  await p.say(ask);
  const said = answerText(await p.reply(ask));
  check("it says the person's answer started the turn (" + said + ")", said.startsWith("Your answer started a new turn of the blueprint; it ends when that turn ends."));
  check("and puts it on no maintainer", !/maintainer/i.test(said));
});

// ---- A ticket's debug output (D17) ----
// Where the installation turns it on, a ticket's actions end with Debug
// output: the ticket's flow and the person's own chats about it, as plain
// text, to copy, download, and file as an issue for someone who may.

const STAMP = /^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ \S/;

/** Opens #431's chat, says `words`, opens Debug output, and resolves with the dialog once its text is read. */
async function openDebugOf(p, sample, words) {
  await p.goto("/t/431", sample);
  await p.find(".obeya-say.obeya-bot .obeya-msg", "#431");
  if (words) { await p.say(words); await p.reply(words); }
  await p.press("#obeya-presses .obeya-btn", "Debug output");
  const dlg = await p.until(() => { const d = p.d.querySelector("dialog.obeya-debug"); return d && d.open ? d : null; });
  await p.until(() => dlg && dlg.querySelector(".obeya-debug-text").value);
  return dlg;
}

designed("the debug output is not there while the setting is off", "not built yet", async (p, check) => {
  await p.goto("/t/431");
  await p.find(".obeya-say.obeya-bot .obeya-msg", "#431");
  await p.find("#obeya-presses .obeya-btn", "Try again");
  check("the chat's actions have no Debug output", !p.d.querySelector("#obeya-presses .obeya-debug-btn"));
  await p.press(".obeya-topic-open");
  await p.until(() => p.d.querySelector("#obeya-sheet .obeya-sheet-pin .obeya-btn"));
  check("nor do the ticket view's", !p.d.querySelector("#obeya-sheet .obeya-debug-btn"));
  p.d.querySelector("#obeya-sheet .obeya-close")?.click();
  await p.until(() => !p.d.getElementById("obeya-sheet").open);
});

designed("Debug output shows the ticket's flow and the person's chat as text, to copy and download", "not built yet", async (p, check) => {
  const key = "sk-" + "x".repeat(40), words = "Is #431 stuck? The model key I use is " + key;
  const dlg = await openDebugOf(p, "debug", words);
  const area = dlg.querySelector(".obeya-debug-text"), text = area.value, lines = text.split("\n");
  check("it is plain text in a read-only text area", area.tagName === "TEXTAREA" && area.readOnly);
  check("it names the ticket first", lines[0] === "Debug output of acme-web #431");
  check("and says when it was read and where each record begins", /^Read at \d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ\. Times are UTC\.$/.test(lines[1])
    && /The ticket's flow is industry's record of #431, from /.test(text));
  const events = lines.slice(2).filter((l) => l && !l.startsWith("    ") && !/^(The ticket's|Your chat|Obeya keeps|Not read)/.test(l));
  check("every event has its UTC time to the second and who (" + events.find((l) => !STAMP.test(l)) + ")", events.length > 3 && events.every((l) => STAMP.test(l)));
  const at = events.map((l) => l.slice(0, 20));
  check("oldest first", at.every((t, i) => i === 0 || at[i - 1] <= t));
  check("the ticket's flow is in it: a label and the factory's comments", /^\S+ \S+ label added tehas:ready$/m.test(text) && / tehas comment \S+ \(bot\) /.test(text));
  check("the person's message is in it, whole", new RegExp("Z alice message in \\S+#\\S+\\n    Is #431 stuck\\? The model key I use is \\[hidden\\]").test(text));
  check("a key never is", !text.includes(key));
  check("the helper's reply and the ticket it was given at that turn", / reply in \S+#\S+\n/.test(text) && / Obeya given to the helper in \S+#\S+, about #431\n    \{/.test(text));
  await p.press("dialog.obeya-debug .obeya-debug-copy", "Copy");
  check("Copy copies the whole text", await p.until(() => p.copied[p.copied.length - 1] === text));
  const md = dlg.querySelector("a.obeya-debug-md"), jl = dlg.querySelector("a.obeya-debug-jsonl");
  check("it downloads as Markdown", !!md && md.download.endsWith(".md") && md.href.startsWith("data:text/markdown")
    && decodeURIComponent(md.href.split(",").slice(1).join(",")).startsWith("# Debug output of acme-web #431\n"));
  const rows = jl ? decodeURIComponent(jl.href.split(",").slice(1).join(",")).trim().split("\n") : [];
  const parsed = rows.map((r) => { try { return JSON.parse(r); } catch (_) { return null; } });
  check("and as JSON Lines, one event a line", !!jl && jl.download.endsWith(".jsonl") && parsed.length === events.length
    && parsed.every((e) => e && STAMP.test(e.at + " x") && "who" in e && e.kind) && !rows.join("").includes(key));
  dlg.querySelector(".obeya-close").click();
  check("it closes", await p.until(() => !p.d.querySelector("dialog.obeya-debug")));
  await p.press(".obeya-topic-open");
  const there = await p.find("#obeya-sheet .obeya-btn", "Debug output");
  check("the ticket view has Debug output too", !!there && there.classList.contains("obeya-debug-btn"));
  p.d.querySelector("#obeya-sheet .obeya-close")?.click();
  await p.until(() => !p.d.getElementById("obeya-sheet").open);
});

designed("the debug output holds the viewer's own chat log only", "not built yet", async (p, check) => {
  const dlg = await openDebugOf(p, "debug", "Why did the check take so long?");
  const text = dlg.querySelector(".obeya-debug-text").value;
  check("it says the chat log is the person's own", text.includes("Your chat log is Obeya's record of your own chats about #431, from "));
  check("their own words are in it", text.includes("alice message in ") && text.includes("Why did the check take so long?"));
  check("another person's chat about the same ticket never is", !/bobby/i.test(text) && !text.includes("Bobby's own question"));
});

designed("File as a GitHub ticket shows only to someone who may file it", "not built yet", async (p, check) => {
  const dlg = await openDebugOf(p, "debug-nofile");
  const file = dlg.querySelector(".obeya-debug-file"), copy = dlg.querySelector(".obeya-debug-copy");
  check("it is not shown at all", !!file && file.hidden);
  check("Copy still is, and works", !!copy && !copy.hidden && !copy.disabled);
});

/** Opens the filing form of a debug output already open, and resolves with its parts. */
async function fileForm(p, dlg) {
  await p.press("dialog.obeya-debug .obeya-debug-file", "File as a GitHub ticket");
  const form = await p.until(() => { const f = dlg.querySelector("form.obeya-debug-form"); return f && !f.hidden ? f : null; });
  const go = [...form.querySelectorAll("button[type=submit]")][0];
  return { form, go, title: form.querySelector("input[name=title]"), expected: form.querySelector("textarea[name=expected]"),
    instead: form.querySelector("textarea[name=instead]"), chat: form.querySelector("input[name=chat]") };
}

designed("filing the debug output asks what was expected, says where it goes, and links the issue", "not built yet", async (p, check) => {
  const dlg = await openDebugOf(p, "debug", "Can it go on?");
  const text = dlg.querySelector(".obeya-debug-text").value;
  const f = await fileForm(p, dlg);
  check("the title is editable, Debug output of the factory and the ticket", !!f.title && !f.title.readOnly && f.title.value === "Debug output of acme-web #431");
  check("what was expected is asked, and needed", !!f.expected && f.expected.required && f.expected.closest("label").textContent.includes("What did you expect to happen?"));
  check("what happened instead is asked, and not needed", !!f.instead && !f.instead.required && f.instead.closest("label").textContent.includes("What happened instead?"));
  check("the chat log is in by default", !!f.chat && f.chat.type === "checkbox" && f.chat.checked && f.chat.closest("label").textContent.includes("Include my chat log"));
  check("it always files in tehas-app/tehas-annex-obeya, with no picker", f.form.textContent.includes("tehas-app/tehas-annex-obeya") && !f.form.querySelector("select"));
  const confirm = dlg.querySelector(".obeya-debug-confirm");
  f.go.click();
  check("without what was expected it goes no further", f.form.hidden === false && confirm.hidden);
  f.expected.value = "It goes on after the check";
  f.title.value = "The check that paused #431";
  f.go.click();
  check("then it asks first, saying the repository is private", await p.until(() => !confirm.hidden)
    && confirm.querySelector(".obeya-debug-public").textContent === "tehas-app/tehas-annex-obeya is private: only people with access to it can read the issue.");
  check("and that the chat log goes in", confirm.querySelector(".obeya-debug-chat").textContent === "Your chat log goes in with the ticket's flow."
    && confirm.querySelector(".obeya-debug-body").value === text);
  const go = await p.press("dialog.obeya-debug .obeya-debug-go", "File it");
  check("filing, the press is busy", go.getAttribute("aria-busy") === "true" && go.disabled);
  const link = await p.until(() => dlg.querySelector(".obeya-debug-said a.obeya-debug-link"));
  check("then the issue's link shows", !!link && link.textContent === "Open issue #901" && /\/tehas-app\/tehas-annex-obeya\/issues\/901$/.test(link.href)
    && dlg.querySelector(".obeya-debug-said").textContent.startsWith("Filed in tehas-app/tehas-annex-obeya."));
});

designed("the chat log can be left out of what is filed", "not built yet", async (p, check) => {
  const words = "Please look at the paused check";
  const dlg = await openDebugOf(p, "debug", words);
  const f = await fileForm(p, dlg);
  f.expected.value = "It goes on";
  f.chat.checked = false;
  f.go.click();
  const confirm = dlg.querySelector(".obeya-debug-confirm");
  check("the confirmation says the chat log is left out", await p.until(() => !confirm.hidden)
    && confirm.querySelector(".obeya-debug-chat").textContent === "Your chat log is left out: only the ticket's flow goes in.");
  const body = confirm.querySelector(".obeya-debug-body").value;
  check("what is filed is the ticket's flow, without the person's lines", body.includes("Your chat log is left out.") && / tehas comment /.test(body)
    && !body.includes(words) && !/ message in | reply in | given to the helper /.test(body));
  await p.press("dialog.obeya-debug .obeya-debug-go", "File it");
  check("and it is filed", !!await p.until(() => dlg.querySelector(".obeya-debug-said a.obeya-debug-link")));
});

// ---- Rooms ----

designed("rooms sit at the foot of the side and open upward", "the built view has no side and no rooms yet", async (p, check) => {
  await p.drawn();
  const side = p.d.getElementById("obeya-side"), rooms = p.d.getElementById("obeya-rooms");
  check("the rooms button is the last thing in the side", !!rooms && rooms.parentElement === side && side.lastElementChild === rooms);
  const btn = p.d.getElementById("obeya-rooms-btn"), pop = p.d.getElementById("obeya-rooms-pop");
  check("its list sits above the button and starts closed", pop.nextElementSibling === btn && pop.hidden && btn.getAttribute("aria-expanded") === "false");
  check("it counts the open rooms", p.d.getElementById("obeya-rooms-n").textContent === "2");
  btn.click();
  check("pressed, it lists every room, whoever opened it", await p.until(() => !pop.hidden && p.all("#obeya-rooms-list .obeya-row").length === 2));
  check("it says how a room starts", /starts from a chat/.test(pop.textContent) && /\/invite/.test(pop.textContent));
  (await p.find("#obeya-rooms-list .obeya-row", "Rate limits")).click();
  check("a room has an address of its own", await p.until(() => p.route() === "/r/rm7q2kx4b"));
  check("the list folds away once a room opens", pop.hidden);
  const head = p.d.getElementById("obeya-topic").textContent;
  check("the head names the room, who opened it and its helpers", /Room/.test(head) && /@bobby/.test(head) && /#412/.test(head) && /#415/.test(head));
  check("two epics and no one over them: the room's own lead", /Lead: \S+, follows and asks for presses/.test(head));
  check("another person's message shows their login", !!p.byText(".obeya-other .obeya-by", "@bobby"));
  check("each helper says which ticket it speaks for", !!p.byText(".obeya-voice .obeya-by", "for epic #412") && !!p.byText(".obeya-voice .obeya-by", "for epic #415"));
  check("the hint says everyone sees it", /Everyone in this factory sees this room/.test(p.d.querySelector(".obeya-hint").textContent));
  await p.reload();
  check("a reload lands in the room", await p.until(() => p.route() === "/r/rm7q2kx4b" && /@bobby/.test(p.d.getElementById("obeya-topic").textContent)));
});

designed("a room is opened from a chat, with a brief made from the tickets alone", "the built view opens no rooms yet", async (p, check) => {
  await p.press("#obeya-chats .obeya-row", "Dark mode");
  await p.until(() => p.route() === "/t/421");
  await p.say("This depends on #418, and the secret plan is ours");
  check("the helper suggests a room", !!await p.find(".obeya-choice", "Talk it through in a room"));
  await p.press(".obeya-choice", "Talk it through in a room");
  const brief = await p.find(".obeya-say.obeya-bot blockquote", "Talk through");
  check("the brief names the tickets and nothing from the chat", !!brief && /#421 and #415/.test(brief.textContent) && !/secret/.test(brief.textContent));
  check("a sub-ticket comes in as its epic", !!brief && !/#418\b/.test(brief.textContent));
  check("nothing opens before the press", p.route() === "/t/421");
  await p.press(".obeya-choice", "Open the room");
  check("the room opens at its address", await p.until(() => /^\/r\/[a-z0-9]{9}$/.test(p.route())));
  check("it says the epic speaks for its ticket", !!await p.find(".obeya-note", "#418 belongs to epic #415"));
  check("the helpers talk on their own", !!await p.find(".obeya-voice .obeya-md", "for a person to make"));
  const move = await p.find(".obeya-choice.obeya-press", "Move #421 before #415");
  const lead = [...p.all(".obeya-voice")].pop();
  check("only the room's lead asks for a press", !!lead && /the room's lead/.test(lead.querySelector(".obeya-by").textContent) && !/for epic/.test(lead.querySelector(".obeya-by").textContent));
  check("nothing moved before the press", !!move && !p.byText(".obeya-note", "moved #421"));
  await p.press(".obeya-choice", "Move #421 before #415");
  check("the press is the person's", !!await p.find(".obeya-note", "@alice moved #421 before #415"));
  check("the room is listed for everyone", p.d.getElementById("obeya-rooms-n").textContent === "3");
  p.d.querySelector("#obeya-topic .obeya-act.obeya-danger").click();
  await p.press("#obeya-confirm .obeya-primary", "Close the room");
  check("closed, it stays readable and stops", !!await p.find(".obeya-note", "closed the room") && p.d.getElementById("obeya-rooms-n").textContent === "2");
});

designed("/invite starts a room from a chat; in a room only /invite works", "the built view knows no /invite yet", async (p, check) => {
  await p.press("#obeya-chats .obeya-row", "Dark mode");
  await p.until(() => p.route() === "/t/421");
  await p.say("/invite #440 #423");
  const brief = await p.find(".obeya-say.obeya-bot blockquote", "Talk through");
  check("the chat's own epic joins, and its sub-ticket folds into it", !!brief && /#421 and #440/.test(brief.textContent) && !/#423/.test(brief.textContent));
  await p.press(".obeya-choice", "Open the room");
  await p.until(() => /^\/r\//.test(p.route()));
  check("one epic in the room: its helper leads", await p.until(() => /Lead: \S+, for epic #421/.test(p.d.getElementById("obeya-topic").textContent)));
  await p.quiet();
  await p.say("/needs");
  check("a command that answers from one's own work stays out", !!await p.find(".obeya-note", "only /invite works"));
  await p.say("/invite #452");
  check("more tickets can join", !!await p.find(".obeya-note", "@alice invited #449") && !!await p.find(".obeya-voice .obeya-by", "for epic #449"));
});

designed("rooms run with no one in them", "the built view has no rooms to run empty yet", async (p, check) => {
  await p.drawn();
  const btn = p.d.getElementById("obeya-rooms-btn");
  check("no unread room at first", !btn.classList.contains("obeya-unread"));
  // The sample news moves #427 at about eight seconds: #412's helper hears it.
  check("a change on the line wakes a room no one has open", await p.until(() => btn.classList.contains("obeya-unread"), newsAt(427, "review") + DEADLINE));
  btn.click();
  const row = await p.find("#obeya-rooms-list .obeya-row.obeya-unread", "Ticket wizard");
  check("the room that talked is marked", !!row);
  row.click();
  check("it says what moved", !!await p.find(".obeya-voice .obeya-md", "#427 moved from"));
});
