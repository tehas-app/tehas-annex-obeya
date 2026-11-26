// Every event an island says is heard: the first view's islands by the page
// itself, the islands loaded later by the page or by obeya-acts.js, which
// loads with them. Read from the sources, so a verb renamed on one side only
// fails here rather than as a press that does nothing. Only islands send
// events, through the kit's emit; the page hears them by the names
// obeya-events.js gives.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = join(dirname(fileURLToPath(import.meta.url)), "..");
const read = (/** @type {string} */ f) => readFileSync(join(HERE, f), "utf8");
/** The draft and change cards the chat draws say what the chat says; the shared parts say nothing, and the islands that draw them say it. */
const PART_OF = { "obeya-draft.render.js": "chat", "obeya-edit.render.js": "chat", "obeya-parts.render.js": "" };
const FIRST = ["topbar", "side", "chat", "composer"];

/** "<island>:<verb>" for each event a file emits. */
function said() {
  const out = new Set();
  for (const f of readdirSync(HERE)) {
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

test("the page hears an island's event by the name the kit gives it", async () => {
  const { islandEvent } = await import("../obeya-events.js");
  const { eventFor } = await import("../kit/island.js");
  const e = eventFor(/** @type {any} */ ({ localName: "obeya-chat" }), "session", { n: 4 });
  assert.equal(islandEvent("chat", "session"), e.type);
});

test("a press told to the person's other windows is heard there by its key", async () => {
  const { windows } = await import("../obeya-events.js");
  /** @type {any[]} */
  const made = [];
  class Channel {
    /** @param {string} name */
    constructor(name) { this.name = name; this.sent = []; this.closed = false; /** @type {any} */ this.onmessage = null; made.push(this); }
    /** @param {unknown} m */
    postMessage(m) { this.sent.push(m); }
    close() { this.closed = true; }
  }
  assert.equal(windows({}, "acme-web", () => {}), null);
  /** @type {string[]} */
  const heard = [];
  const peers = windows({ BroadcastChannel: Channel }, "acme-web", (k) => heard.push(k));
  assert.ok(peers);
  peers.tell("t:431");
  made[0].onmessage({ data: "releases" });
  made[0].onmessage({ data: { not: "a key" } });
  peers.close();
  assert.deepEqual([made[0].name, made[0].sent, heard, made[0].closed], ["obeya-presses:acme-web", ["t:431"], ["releases"], true]);
});

// A page that reconnects keeps its standing note unless told otherwise, so
// each hello takes it away and the server tells the reach again after the
// hello while it is out (OB-68, hard rule 4): a note left from a stream that
// ended would say "trying again" while a healthy one runs.
test("each hello takes the standing reach note away", () => {
  const page = read("obeya-page.js");
  assert.match(page, /else if \(e\.kind === LIVE\.opened\) toast\("", null\);/);
});

test("the live stream's kinds are the ones the server writes, reach among them", async () => {
  const { LIVE } = await import("../obeya-events.js");
  const live = readFileSync(join(HERE, "..", "src", "live.rs"), "utf8");
  const names = live.slice(live.indexOf("fn name(&self)"), live.indexOf("fn frame(&self)"));
  const server = [...names.matchAll(/News::\w+ \{? ?(?:\.\. )?\}? ?=> "([a-z_]+)"/g)].map((m) => m[1]);
  assert.deepEqual([...Object.values(LIVE)].sort(), server.sort());
  assert.equal(LIVE.reach, "reach");
});
