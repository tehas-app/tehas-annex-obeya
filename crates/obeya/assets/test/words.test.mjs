// The page's copies of the server's words, limits and forms, held equal to
// the Rust constants they copy. The constants are read from the Rust source
// by name, so a change on either side fails here until the other follows.
// No DOM: only the pure modules are imported, the rest is read as text.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { CHANGE, CLOSE_AS, CMD_NAME, PRESS, STAGES, UNREADABLE } from "../obeya-text.js";
import { CHAT_ID, STAGE_IDS, parse } from "../obeya-route.js";
import { whoOf } from "../obeya-search.model.js";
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

const state = source("../core/src/decide/state.rs");
const asks = source("../core/src/asks.rs");
const presses = source("../core/src/decide/presses.rs");
const refs = source("../core/src/decide/refs.rs");
const commands = source("../core/src/decide/commands.rs");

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
  // The rule is one since OB-75c: the shared CMD_NAME in obeya-text.js,
  // its bound length and the letter run read against the server's number.
  assert.match(CMD_NAME.source, /^\^\[a-z\]\[a-z0-9-\]\{0,(\d+)\}\$$/, "CMD_NAME's shape");
  assert.equal(+CMD_NAME.source.match(/\{0,(\d+)\}/)[1] + 1, most);
  const form = page("obeya-commands.render.js");
  assert.match(form, /aria-label="Command name" pattern=\$\{CMD_NAME\.source\} maxlength="(\d+)"/, "the Commands form's name");
  assert.equal(+form.match(/pattern=\$\{CMD_NAME\.source\} maxlength="(\d+)"/)[1], most);
  assert.match(page("obeya-acts.render.js"), /CMD_NAME\.test\(x\.name\)/, "saveCommand's check");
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

// OB-75c (survey items D14 and D20): the page's two copies of the command
// name rule, and its two "Unreadable" words, are each one now. The pins on
// the two users sit in the length test above; this one holds what the rule
// takes and refuses, and the form's cap equal to the rule's own bound.
test("a command's name is one rule, held by the save and the form", () => {
  assert.ok(CMD_NAME.test("weekly") && CMD_NAME.test("a-1"), "the rule refuses what the page allows");
  assert.ok(!CMD_NAME.test("Weekly") && !CMD_NAME.test("1x") && !CMD_NAME.test("a".repeat(33)) && !CMD_NAME.test(""), "the rule takes what the page refuses");
  // One rule, one length: the form's literal cap equals the rule's bound,
  // so the two cannot drift apart.
  assert.equal(+page("obeya-commands.render.js").match(/pattern=\$\{CMD_NAME\.source\} maxlength="(\d+)"/)[1],
    +CMD_NAME.source.match(/\{0,(\d+)\}/)[1] + 1, "the form's cap is the rule's bound");
  assert.equal(whoOf({}), UNREADABLE);
  assert.equal(whoOf({ who: "Aino" }), "Aino");
});

// The sign-in card strips the server's kept-line from its head and says it
// below: together the card's two parts must be the server's sentence, word
// for word. The sentence is obeya_core::plain::SIGN_IN (OB-75e); it sat in
// web.rs before, and this reads whichever file holds it today.
test("the sign-in card's words are the server's sentence", () => {
  const holders = [source("../core/src/plain.rs"), source("src/web.rs")].filter((t) => /\bconst SIGN_IN:/.test(t));
  assert.equal(holders.length, 1, "SIGN_IN sits in neither plain.rs nor web.rs, or in both");
  const server = one(holders[0], /\bconst SIGN_IN: &str = "([^"]+)";/, "SIGN_IN")[1];
  const card = page("obeya-signin.js");
  const head = one(card, /\|\| "([^"]+)"\)\.replace/, "the card's head fallback")[1];
  const kept = one(card, /face\("obeya-hello-face"\), el\("h1", null, head\), el\("p", null, "([^"]+)"\)/, "the card's kept line")[1];
  assert.equal(server, head + " " + kept);
});
