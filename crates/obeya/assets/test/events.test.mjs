// Every event an island says is heard: the first view's islands by the page
// itself, the islands loaded later by the page or by obeya-acts.js, which
// loads with them. Read from the sources, so a verb renamed on one side only
// fails here rather than as a press that does nothing.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = join(dirname(fileURLToPath(import.meta.url)), "..");
const read = (/** @type {string} */ f) => readFileSync(join(HERE, f), "utf8");
/** The draft and change cards the chat draws say what the chat says; the shared parts say nothing; Prioritize, pressed from several islands, says its own. */
const PART_OF = { "obeya-draft.render.js": "chat", "obeya-edit.render.js": "chat", "obeya-parts.render.js": "", "obeya-prioritize.js": "prioritize" };
const FIRST = ["topbar", "side", "chat", "composer"];

/** "<island>:<verb>" for each event a file emits. */
function said() {
  const out = new Set();
  for (const f of readdirSync(HERE)) {
    // A press may also send its event by name, as the frozen band's View session does.
    if (/^obeya-.*\.js$/.test(f)) for (const m of read(f).matchAll(/new CustomEvent\("obeya-([a-z]+):([a-z-]+)"/g)) out.add(m[1] + ":" + m[2]);
    const island = f in PART_OF ? PART_OF[f] : (f.match(/^obeya-([a-z]+)\.render\.js$/) || [])[1];
    if (!island) continue;
    const src = read(f);
    for (const m of src.matchAll(/(?:emit|go)\("([a-z-]+)"/g)) out.add(island + ":" + m[1]);
    for (const m of src.matchAll(/item\([^,]+, "[^"]+", "([a-z-]+)"\)/g)) out.add(island + ":" + m[1]);
  }
  return out;
}

/** The events a file hears, from its keys "<islands>:<verb>". @param {string} f */
function heard(f) {
  const out = new Set();
  for (const m of read(f).matchAll(/^\s+"([a-z ]+):([a-z-]+)":/gm)) for (const n of m[1].split(" ")) out.add(n + ":" + m[2]);
  return out;
}

test("every event an island says is heard", () => {
  const page = heard("obeya-page.js"), acts = heard("obeya-acts.render.js"), lost = [];
  for (const e of said()) {
    const first = FIRST.includes(e.split(":")[0]);
    if (first ? !page.has(e) : !page.has(e) && !acts.has(e)) lost.push(e);
  }
  assert.deepEqual(lost, []);
});

test("nothing is heard that no island says", () => {
  const s = said(), extra = [...heard("obeya-page.js"), ...heard("obeya-acts.render.js")].filter((e) => !s.has(e));
  assert.deepEqual(extra, []);
});
