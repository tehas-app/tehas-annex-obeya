// The bodies Obeya's pages send to the page API, held in
// test/page-bodies.json, which the server reads through its request types
// (src/web/requests.rs, `every_body_the_pages_send_reads_as_its_request`):
// a body that the types refuse with a 400 fails there. Each body here is
// made by the page's own ask (obeya-routes.js, `pressBody` among them),
// with arguments of each shape its JSDoc types and its callers give: the
// keys a caller may leave out are left out once, and a press offered by
// industry goes with its other fields.
//
//   OBEYA_WRITE_BODIES=1 node --test test/bodies.test.mjs
//
// writes the file again after an ask's body changes.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

globalThis.document = /** @type {any} */ ({ body: { dataset: { obeyaFactory: "acme" } } });

const { ask } = await import("../obeya-routes.js");

const FILE = join(dirname(fileURLToPath(import.meta.url)), "page-bodies.json");

/** @type {{ method: string, url: string, body: string | undefined }[]} */
let sent = [];
globalThis.fetch = /** @type {any} */ (async (/** @type {string} */ url, /** @type {any} */ init) => {
  sent.push({ method: init.method, url, body: init.body });
  return new Response("{}", { status: 200 });
});

/** Each ask, once for each shape of body its callers send. @type {[string, () => Promise<any>][]} */
const SENT = [
  ["signIn", () => ask.signIn("c0de", "v".repeat(43))],
  ["signOut", () => ask.signOut()],
  ["clearHistory", () => ask.clearHistory()],
  ["newChat", () => ask.newChat()],
  ["removeChat", () => ask.removeChat("c1", false, false)],
  ["removeChat", () => ask.removeChat("c1", true, true)],
  ["say", () => ask.say("c1", "hi", [], 3)],
  ["say", () => ask.say("c1", "", ["f1", "f2"], 3)],
  ["choose", () => ask.choose("c1", 4, "yes", 3)],
  ["pressLine", () => ask.pressLine("c1", 4, 3)],
  ["draft", () => ask.draft("c1", true, [true, false], 3)],
  ["draft", () => ask.draft("c1", false, [], 3)],
  ["fileDraft", () => ask.fileDraft("c1", 3)],
  ["keepDraft", () => ask.keepDraft("c1", 3)],
  ["pin", () => ask.pin("c1", true)],
  ["pin", () => ask.pin("c1", false)],
  ["markRead", () => ask.markRead("c1")],
  ["upload", () => ask.upload("c1", "a.png", "AAAA")],
  ["upload", () => ask.upload("c1", "empty.txt", "")],
  ["act", () => ask.act(431, { kind: "hold", reason: "Waiting." })],
  ["act", () => ask.act(431, { kind: "reply", text: "Go on." })],
  ["act", () => ask.act(431, { kind: "answer", choice: "Yes" })],
  ["act", () => ask.act(431, { kind: "close", reason: "duplicate", of: 12, note: null })],
  ["act", () => ask.act(431, { kind: "close", reason: "completed", of: null, note: "Done here." })],
  ["act", () => ask.act(431, { kind: "plan" })],
  ["act", () => ask.act(431, { kind: "offered", act: { kind: "start" } })],
  ["act", () => ask.act(431, { kind: "offered", act: { kind: "top", text: "Move to the front", enabled: true, why: null } })],
  ["act", () => ask.act(431, { kind: "offered", act: { kind: "answer", choice: "Yes" } })],
  ["comment", () => ask.comment(431, "Yes.")],
  ["report", () => ask.report(431, { title: "t", expected: "a", instead: "", body: "out" })],
  ["plan", () => ask.plan()],
  ["apply", () => ask.apply("b1")],
  ["apply", () => ask.apply(undefined)],
  ["moveUnit", () => ask.moveUnit({ issue: 431 }, "next", 2, "b1")],
  ["moveUnit", () => ask.moveUnit({ epic: 415, issue: null }, "backlog", 0, undefined)],
  ["prepare", () => ask.prepare("minor")],
  ["release", () => ask.release("patch")],
  ["anchors", () => ask.anchors(true, false)],
  ["toured", () => ask.toured()],
  ["addCommand", () => ask.addCommand("ship", "Ship it.", true)],
  ["addCommand", () => ask.addCommand("ship", "Ship it.")],
  ["shareCommand", () => ask.shareCommand("ship", false)],
  ["removeCommand", () => ask.removeCommand("ship")],
];

/** What the asks above send, as the file holds it. */
async function bodies() {
  const out = [];
  for (const [name, run] of SENT) {
    sent = [];
    await run();
    assert.equal(sent.length, 1, name);
    out.push({ name, method: sent[0].method, path: sent[0].url, body: sent[0].body ?? null });
  }
  return out;
}

test("every ask that writes is among the bodies the server's types read", () => {
  const reads = new Set(["chat", "ticketChat", "sessionPage", "debug", "search"]);
  const writes = Object.keys(ask).filter((n) => !reads.has(n)).sort();
  assert.deepEqual([...new Set(SENT.map((s) => s[0]))].sort(), writes);
});

test("page-bodies.json is what the pages' asks send, byte for byte", async () => {
  const got = JSON.stringify(await bodies(), null, 1) + "\n";
  if (process.env.OBEYA_WRITE_BODIES) writeFileSync(FILE, got);
  assert.equal(readFileSync(FILE, "utf8"), got);
});
