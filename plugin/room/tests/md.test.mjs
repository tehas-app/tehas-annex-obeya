// The room's Markdown, md.ts: every text comes to an end. A line that no
// branch takes would hold the page for ever, so each text is drawn in a
// process of its own, which is ended when it takes too long.
import test from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";

const MD = new URL("../dist/view/md.js", import.meta.url);
const PROTOTYPE = new URL("../prototype/index.html", import.meta.url);

/** The prototype's own functions, as its page has them. */
function ofPrototype() {
  const page = readFileSync(PROTOTYPE, "utf8");
  // On one line, or to the first brace that begins one.
  const of = (name) => {
    const found = page.match(new RegExp(`^function ${name}\\(.*(?:\\}|\\{\\n[^]*?^\\})$`, "m"));
    assert.ok(found, "the prototype has " + name);
    return found[0] + "\n";
  };
  return ["esc", "inline", "md"].map(of).join("");
}

/** The HTML of each of `texts`, by the room and by the prototype, which draw alike. */
function drawn(texts) {
  const by = (md) => {
    const code = `${md}\nprocess.stdout.write(JSON.stringify(JSON.parse(process.argv[1]).map((t) => md(t))));`;
    const r = spawnSync(process.execPath, ["--input-type=module", "-e", code, JSON.stringify(texts)], { timeout: 20_000, encoding: "utf8" });
    assert.equal(r.error, undefined, "it did not come to an end");
    assert.equal(r.status, 0, r.stderr.slice(0, 400));
    return JSON.parse(r.stdout);
  };
  const room = by(`import { md } from ${JSON.stringify(MD.href)};`);
  assert.deepEqual(by(ofPrototype()), room, "the prototype draws the same");
  return room;
}

test("a mark with nothing after it is drawn, and the text goes on", () => {
  const marks = ["#", "##", "######", "-", "*", "1.", "2)", ">", "```", "**", "_", "`", "[", "[a]("];
  const texts = marks.flatMap((m) => [m, m + " "].flatMap((l) => [l, "first\n" + l + "\nlast"]));
  const got = drawn(texts);
  for (const [i, html] of got.entries()) if (texts[i].startsWith("first")) assert.ok(html.startsWith("<p>first") && html.includes("last"), texts[i] + ": " + html);
});

test("a heading mark alone is shown as it was written, and a heading stays one", () => {
  assert.deepEqual(drawn(["## ", "Hello\n## \nmore", "## Title\ntext"]), ["<p>## </p>", "<p>Hello</p><p>## <br>more</p>", "<h3>Title</h3><p>text</p>"]);
});
