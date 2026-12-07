// The page's copies of the server's words, limits and forms, held equal to
// the Rust constants they copy. The constants are read from the Rust source
// by name, so a change on either side fails here until the other follows.
// No DOM: only the pure modules are imported, the rest is read as text.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { CHANGE, CLOSE_AS, NAME_RULE, NEEDS_DUPLICATE, NEVER_PULLED, NOT_HERE, NOT_HERE_HEADING, NOTHING_NEEDS, PRESS, SEARCH_UNREAD, STAGES } from "../obeya-text.js";
import { CHAT_ID, STAGE_IDS, parse } from "../obeya-route.js";
import { FIRST, rest } from "../obeya-fit.js";
import { render } from "../obeya-markdown.js";

const HERE = new URL("../", import.meta.url);
/** @param {string} path under crates/obeya */
const source = (path) => readFileSync(new URL("../" + path, HERE), "utf8");
/** @param {string} path under crates/obeya/assets */
const page = (path) => readFileSync(new URL(path, HERE), "utf8");

/** The one match of `re` in `text`, or a failure that names what is missing. @param {string} text @param {RegExp} re @param {string} what */
function one(text, re, what) {
  const m = text.match(re);
  assert.ok(m, what + " is not where this test reads it");
  return m;
}
/** A Rust string list: `["a", "b"]`. @param {string} list */
const words = (list) => [...list.matchAll(/"([^"]*)"/g)].map((m) => m[1]);
/** A Rust or JavaScript integer expression of literals: `60_000`, `10 << 20`, `10 * 1024 * 1024`. @param {string} e */
function number(e) {
  const t = e.replace(/_/g, "").trim();
  assert.match(t, /^\d+(\s*(<<|\*)\s*\d+)*$/, "not a plain number: " + e);
  return t.split(/\s*(<<|\*)\s*/).reduce((acc, x, i, all) => (i === 0 ? +x : i % 2 ? acc : all[i - 1] === "<<" ? acc * 2 ** +x : acc * +x), 0);
}
/** A Rust constant's value, by name. @param {string} text @param {string} name */
const rustConst = (text, name) => number(one(text, new RegExp("\\bconst " + name + ": \\w+ = ([^;]+);"), name)[1]);
/** A Rust string constant's value, by name. @param {string} text @param {string} name */
const rustString = (text, name) => one(text, new RegExp("\\b(?:pub )?const " + name + ": &str =\\s*\"([^\"]*)\";"), name)[1];

const state = source("../core/src/decide/state.rs");
const asks = source("../core/src/asks.rs");
const presses = source("../core/src/decide/presses.rs");
const refs = source("../core/src/decide/refs.rs");
const commands = source("../core/src/decide/commands.rs");
const closing = source("../core/src/decide/closing.rs");
const needs = source("../core/src/decide/needs.rs");
const ansSkills = source("../core/src/answers/skills.rs");
const decSkills = source("../core/src/decide/skills.rs");
const webApi = source("src/web/api.rs");
const webFile = source("src/web.rs");
// The fixture's modules split by answer (#456); these tests read the
// part that holds the words they hold equal.
const sentSkillsFixture = source("src/fixture/sent/skills.rs");
const worldFixture = source("src/fixture/world.rs");
const stateViewFixture = source("src/fixture/state/view.rs");

test("the stage words are decide::state::Stage::WORDS, in order", () => {
  const rust = words(one(state, /const WORDS: \[&'static str; 7\] =\s*(\[[^\]]*\])/, "Stage::WORDS")[1]);
  assert.deepEqual(STAGES.map(([k]) => k), rust);
  assert.deepEqual(STAGE_IDS, rust.concat("other"));
});

test("a stage as a status change names it is Stage::name", () => {
  const body = one(state, /fn name\(self\) -> &'static str \{([\s\S]*?)\n {4}\}/, "Stage::name")[1];
  const rust = Object.fromEntries([...body.matchAll(/Stage::(\w+) => "([^"]*)"/g)].map((m) => [m[1].toLowerCase(), m[2]]));
  assert.deepEqual(CHANGE, rust);
});

test("the press kinds are asks::PressKind::WORDS", () => {
  const rust = words(one(asks, /const WORDS: \[&'static str; 9\] = (\[[^\]]*\])/, "PressKind::WORDS")[1]);
  // An answer's label is its choice, so PRESS has no word for it; closing is
  // the page's own dialog, which the helper never offers.
  assert.deepEqual(Object.keys(PRESS).filter((k) => k !== "close").concat("answer").sort(), [...rust].sort());
  // The row's order (obeya-fit.js) names only press words: the safe ones
  // first, the decisive ones after, then the rest in industry's order.
  for (const k of FIRST) assert.ok(rust.includes(k), k);
  assert.deepEqual(rest(rust.filter((k) => !FIRST.includes(k)).map((kind) => ({ kind }))).map((a) => a.kind), ["release", "start", "retry", "answer", "reply"]);
});

test("a press's label is decide::presses::press_label's", () => {
  const body = one(presses, /fn press_label\([^)]*\) -> String \{([\s\S]*?)\n\}/, "press_label")[1];
  // Each arm names its press by PressKind's variant, whose word is its
  // name in lower case, one of PressKind::WORDS.
  const kinds = words(one(asks, /const WORDS: \[&'static str; 9\] = (\[[^\]]*\])/, "PressKind::WORDS")[1]);
  const rust = Object.fromEntries([...body.matchAll(/\(PressKind::(\w+), _\) => "([^"]*)"\.to_owned\(\)/g)].map((m) => [m[1].toLowerCase(), m[2]]));
  for (const k of Object.keys(rust)) assert.ok(kinds.includes(k), k);
  rust.reply = one(presses, /const REPLY: &str = "([^"]*)";/, "REPLY")[1];
  assert.ok(Object.keys(rust).length >= 8, "press_label's labels are not where this test reads them");
  for (const [k, v] of Object.entries(rust)) assert.equal(PRESS[k], v, k);
});

test("the ways to close are asks::CloseReason::WORDS", () => {
  const rust = words(one(asks, /const WORDS: \[&'static str; 3\] = (\[[^\]]*\])/, "CloseReason::WORDS")[1]);
  assert.deepEqual(CLOSE_AS.map(([k]) => k), rust);
});

test("the draft kinds are asks::DraftKind::WORDS, as the page reads them", () => {
  const rust = words(one(asks, /const WORDS: \[&'static str; 2\] = (\[[^\]]*\])/, "DraftKind::WORDS")[1]);
  assert.deepEqual(rust, ["idea", "problem"]);
  // The page reads a draft's kind only through obeya-text.js's isProblem,
  // whose word must stay one of the two; neither model compares one itself.
  const text = page("obeya-text.js");
  assert.equal(one(text, /export const isProblem = \(d\) => d\.kind === "([^"]*)";/, "isProblem's word")[1], rust[1]);
  for (const f of ["obeya-chat.model.js", "obeya-ticket.model.js"]) {
    assert.doesNotMatch(page(f), /\.kind\s*={2,3}\s*"(idea|problem)"/, f + " reads a draft kind itself");
  }
});

test("the input limits are the server's", () => {
  const message = rustConst(source("../core/src/decide/limits.rs"), "MESSAGE_CHARS");
  const reply = rustConst(source("../core/src/decide/blueprint.rs"), "REPLY_MAX");
  const note = rustConst(source("../core/src/decide/closing.rs"), "CLOSE_NOTE_CHARS");
  const file = rustConst(source("../core/src/decide/limits.rs"), "FILE_BYTES");
  const pins = rustConst(source("../core/src/decide/limits.rs"), "PINS_MAX");
  const hold = rustConst(source("../core/src/decide/limits.rs"), "HOLD_REASON_CHARS");
  const composer = page("obeya-composer.render.js"), acts = page("obeya-acts.render.js");
  assert.equal(+one(page("obeya.html"), /id="obeya-box"[^>]*maxlength="(\d+)"/, "the shell's box")[1], message);
  assert.equal(+one(composer, /id="obeya-box"[^>]*maxlength="(\d+)"/, "the box")[1], message);
  assert.equal(number(one(composer, /f\.size > ([\d\s*<_]+)\)/, "the file limit")[1]), file);
  assert.equal(+one(acts, /"Your answer to its open points", required: true, minLength: 1, maxLength: (\d+)/, "the reply's limit")[1], reply);
  assert.equal(+one(acts, /const NOTE_MAX = (\d+);/, "the note's limit")[1], note);
  assert.equal(+one(acts, /placeholder: "Why hold it\?", required: true, maxLength: (\d+)/, "the hold reason's limit")[1], hold);
  assert.equal(+one(page("obeya-mega.render.js"), /" of (\d+) pinned\./, "the pin cap")[1], pins);
  // The toast for a file too big names the limit in MB, as the server's
  // refusal does (web/api.rs `upload`, from FILE_BYTES).
  assert.equal(+one(page("obeya-page.js"), /" is larger than (\d+) MB, so it was not added\."/, "the file toast")[1], file / 2 ** 20);
});

test("the debug form's limits are ReportAsk's", () => {
  const debug = page("obeya-debug.js");
  /** A field's maxLength, by its name. @param {string} name */
  const field = (name) => +one(debug, new RegExp("\\(" + name + ", \\{ name: \"" + name + "\",[^}]*maxLength: (\\d+)"), name)[1];
  assert.equal(field("title"), rustConst(asks, "TITLE_MAX"));
  assert.equal(field("expected"), rustConst(asks, "SAID_MAX"));
  assert.equal(field("instead"), rustConst(asks, "SAID_MAX"));
});

test("an address keeps as many search words as decide::limits takes", () => {
  const most = rustConst(source("../core/src/decide/limits.rs"), "SEARCH_CHARS");
  const route = page("obeya-route.js");
  assert.equal(+one(route, /r\.q = \(p\.q \|\| ""\)\.trim\(\)\.slice\(0, (\d+)\);/, "the search words")[1], most);
  assert.equal(+one(route, /l\.filter = p\.filter\.slice\(0, (\d+)\);/, "a list's filter")[1], most);
});

test("the chat id form is decide::refs's", () => {
  const chars = one(refs, /const CHAT_ID_CHARS: &\[u8\] = b"([a-z0-9]+)";/, "CHAT_ID_CHARS")[1];
  const len = rustConst(refs, "CHAT_ID_LEN");
  assert.match(refs, /s\.bytes\(\)\.any\(\|b\| b\.is_ascii_lowercase\(\)\)/, "is_chat_id asks for a letter");
  assert.equal(CHAT_ID.source, "^(?=[0-9]*[a-z])[" + chars + "]{" + len + "}$");
  assert.ok(CHAT_ID.test("k7m2q9x4a") && !CHAT_ID.test("234567892") && !CHAT_ID.test("k7m2q9x4i"));
});

test("a ticket number in an address is decide::refs::ticket_number's", () => {
  assert.match(refs, /!s\.is_empty\(\) && s\.len\(\) <= 9 && !s\.starts_with\('0'\)/, "ticket_number's rule");
  assert.deepEqual(parse("/t/123456789").chat, { n: 123456789 });
  // Any other path is a chat no one can have: the page says it is missing.
  for (const t of ["/t/0", "/t/0123", "/t/1234567890"]) assert.deepEqual(parse(t).chat, { cid: "" }, t);
});

test("a command's name is as long as decide::commands takes", () => {
  const most = rustConst(commands, "NAME_CHARS");
  assert.match(commands, /s\.len\(\) <= NAME_CHARS/, "is_command_name reads NAME_CHARS");
  assert.equal(+one(page("obeya-commands.render.js"), /aria-label="Command name" pattern="\[a-z\]\(\[a-z0-9\]\|-\)\*" maxlength="(\d+)"/, "the Commands form's name")[1], most);
  assert.equal(+one(page("obeya-acts.render.js"), /!\/\^\[a-z\]\[a-z0-9-\]\{0,(\d+)\}\$\/\.test\(x\.name\)/, "saveCommand's check")[1] + 1, most);
});

test("the Commands form's name rule holds in a browser, as the save's does", () => {
  // A browser reads pattern with the v flag and drops one that does not compile,
  // and under v a bare dash in a class does not.
  const p = one(page("obeya-commands.render.js"), /aria-label="Command name" pattern="([^"]+)"/, "the Commands form's name")[1];
  const form = new RegExp(`^(?:${p})$`, "v");
  const save = new RegExp(one(page("obeya-acts.render.js"), /!\/(\^\[a-z\][^/]*)\/\.test\(x\.name\)/, "saveCommand's check")[1]);
  for (const name of ["weekly", "a", "stand-up", "q4-plan2", "a--b", "a-"]) {
    assert.ok(form.test(name) && save.test(name), `${name} is taken`);
  }
  for (const name of ["Weekly", "1x", "-a", "stand up", "weekly!", "ä"]) {
    assert.ok(!form.test(name) && !save.test(name), `${name} is refused`);
  }
});

test("a command in a message chips as decide::commands::command_of reads it", () => {
  // command_of reads a name of any length; the 32 is for saving one.
  const of = one(commands, /pub fn command_of[\s\S]*?\n\}/, "command_of")[0];
  assert.match(of, /!\(c\.is_ascii_lowercase\(\) \|\| c\.is_ascii_digit\(\) \|\| c == '-'\)/, "command_of's name characters");
  assert.match(of, /name\.bytes\(\)\.next\(\)\.is_some_and\(\|c\| c\.is_ascii_lowercase\(\)\)/, "command_of asks for a first letter");
  assert.doesNotMatch(of, /NAME_CHARS|name\.len\(\)|\.take\(/, "command_of has no length cap");
  one(page("obeya-markdown.js"), /t\.match\(\/\^\\\/\(\[a-z\]\[a-z0-9-\]\*\)\(\?=\\s\|\$\)\/\)/, "a command in a message");
  /** @param {string} name */
  const cmd = (name) => render("/" + name + " now", { cmd: true }).includes("obeya-cmd-chip");
  assert.ok(cmd("a".repeat(rustConst(commands, "NAME_CHARS") + 1)) && cmd("a-9") && !cmd("9a") && !cmd("A"));
});

test("a chat named in a message links as decide::refs::chat_refs mentions it", () => {
  // The same samples as tests/it/decide/refs.rs reads: one form for a
  // mention and a link, is_chat_id's.
  assert.match(refs, /if is_chat_id\(&word\) && !out\.contains\(&word\)/, "chat_refs reads is_chat_id");
  /** @type {{ text: string, chats: string[] }[]} */
  const samples = JSON.parse(source("tests/chat-ref-samples.json"));
  assert.ok(samples.length >= 5);
  const any = { chat: () => ({ helper: "Mustikka", title: "A chat" }) };
  for (const { text, chats } of samples) {
    const linked = [...render(text, any).matchAll(/href="\/c\/([^"]*)"/g)].map((m) => m[1]);
    assert.deepEqual([...new Set(linked)], chats, text);
  }
});

// A closing's "Duplicate of" is a field read kindly ("0123" is #123), while
// a ticket number in an address is read strictly (decide::refs::ticket_number
// refuses a leading zero): two inputs, each with its own rule (the PM's
// ruling, 2026-11-24). This pins the field's reading.
test("a duplicate's number is read kindly from what is typed", () => {
  assert.match(page("obeya-acts.render.js"), /const dupOf = \(v\) => \{ const m = \/\^\\s\*#\?\(\\d\{1,9\}\)\\b\//);
});

test("the command-name refusal is decide::commands::NAME_RULE, once on the page", () => {
  assert.equal(NAME_RULE, rustString(commands, "NAME_RULE"));
  assert.match(source("src/web/chat.rs"), /say\(decide::commands::NAME_RULE\)/, "the helper says the owning const");
  assert.match(webApi, /error\(StatusCode::CONFLICT, decide::commands::NAME_RULE\)/, "the API refuses with the owning const");
  assert.doesNotMatch(page("obeya-acts.render.js"), /Use lowercase letters, digits and dashes/, "the page reads the copy, never writes it");
  assert.match(page("obeya-acts.render.js"), /P\.toast\(NAME_RULE\)/, "saveCommand toasts the copy");
});

test("the duplicate's refusal is decide::closing::NEEDS_DUPLICATE, once on the page", () => {
  assert.equal(NEEDS_DUPLICATE, rustString(closing, "NEEDS_DUPLICATE"));
  assert.match(closing, /return Err\(NEEDS_DUPLICATE\.to_owned\(\)\);/, "close_request returns the owning const");
  assert.match(worldFixture, /refused\(409, decide::closing::NEEDS_DUPLICATE\)/, "the fixture refuses with the owning const");
  assert.doesNotMatch(page("obeya-acts.render.js"), /Name the ticket it duplicates\./, "the dialog reads the copy, never writes it");
  assert.match(page("obeya-acts.render.js"), /of == null \? NEEDS_DUPLICATE :/, "the dialog sets it from the copy");
});

test("the frozen hold is decide::frozen::NEVER_PULLED, once on the page", () => {
  const frozen = source("../core/src/decide/frozen.rs");
  assert.equal(NEVER_PULLED, rustString(frozen, "NEVER_PULLED"));
  assert.match(source("src/web/chat.rs"), /decide::frozen::NEVER_PULLED/, "the press refuses with the owning const");
  assert.match(worldFixture, /refused\(409, decide::frozen::NEVER_PULLED\)/, "the fixture refuses with the owning const");
  assert.match(stateViewFixture, /then_some\(decide::frozen::NEVER_PULLED\)/, "the fixture's hold says it from the const");
  assert.doesNotMatch(page("obeya-session.js"), /Work in progress is never pulled from the production line\./, "the session view reads the copy, never writes it");
  assert.match(page("obeya-session.js"), /NEVER_PULLED \+ " This view only reads it\."/ , "the session view composes the copy");
  assert.ok(source("src/system-ticket.md").includes(NEVER_PULLED), "the prompt says the one sentence");
});

test("the skills answer names its API and chat once", () => {
  assert.equal(rustString(ansSkills, "CHAT"), "obeya");
  assert.match(ansSkills, /pub const API: u64 = 1;/, "the answer's API const");
  assert.match(decSkills, /a\.api == Skills::API/, "skills_hold reads the API const");
  assert.match(decSkills, /a\.chat == Skills::CHAT/, "skills_hold reads the chat const");
  assert.match(decSkills, /c == Skills::CHAT/, "a skill's chats read the chat const");
  assert.match(sentSkillsFixture, /chats: \[Skills::CHAT\]/, "the fixture serves the chat const");
  assert.match(sentSkillsFixture, /api: Skills::API,\n\s+chat: Skills::CHAT,/, "the fixture's sample answer serves them");
  assert.match(worldFixture, /api: Skills::API,\n\s+chat: Skills::CHAT,/, "the fixture's empty answer serves them");
});

test("the empty needs line is decide::needs::NOTHING, once on the page", () => {
  assert.equal(NOTHING_NEEDS, rustString(needs, "NOTHING"));
  assert.match(source("src/web/chat.rs"), /say\(decide::needs::NOTHING\)/, "the helper says the owning const");
  assert.doesNotMatch(page("obeya-side.render.js"), /Nothing needs you right now\./, "the side reads the copy, never writes it");
  assert.match(page("obeya-side.render.js"), /\$\{NOTHING_NEEDS\}/, "the side says it from the copy");
});

test("an unreadable search and a missing chat are the server's, once on the page", () => {
  assert.equal(SEARCH_UNREAD, rustString(webApi, "SEARCH_UNREAD"));
  assert.doesNotMatch(page("obeya-list.model.js"), /Search cannot be read just now\./, "the list reads the copy, never writes it");
  assert.match(page("obeya-list.model.js"), /\? SEARCH_UNREAD :/, "the list says it from the copy");
  assert.doesNotMatch(page("obeya-search.render.js"), /Search cannot be read just now\./, "the box reads the copy, never writes it");
  assert.match(page("obeya-search.render.js"), /\$\{x\.down \? SEARCH_UNREAD :/, "the box says it from the copy");
  assert.equal(NOT_HERE, rustString(webFile, "NOT_HERE"));
  assert.equal(NOT_HERE_HEADING, NOT_HERE.replace(/\.$/, ""), "the heading is the sentence without its period");
  assert.doesNotMatch(page("obeya-chat.render.js"), /This chat is not here/, "the chat view reads the copies, never writes them");
  assert.match(page("obeya-chat.render.js"), /NOT_HERE_HEADING :/, "the heading reads the heading copy");
  assert.ok(NOT_HERE.endsWith("."), "the sentence carries its own period");
  assert.doesNotMatch(page("obeya-chat.render.js"), /\$\{NOT_HERE\}\.\s/, "the note adds no second period after the sentence");
  assert.match(page("obeya-chat.render.js"), /\$\{NOT_HERE\} <a href="\.\/"[\s\S]*Start a new chat<\/a>/, "the note renders the sentence, a space and the link, as main does");
});
