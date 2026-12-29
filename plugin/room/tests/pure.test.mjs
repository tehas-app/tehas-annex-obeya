// The room's pure modules, text.ts and md.ts, on made up input (coding rule
// R13 of tehas-standard): each law holds for whatever people write.
import { createRequire } from "node:module";
import test from "node:test";
import assert from "node:assert/strict";
import fc from "fast-check";
import { esc, md } from "../dist/view/md.js";
import { ago, minor, ms, repoName, short, sizeOf } from "../dist/view/text.js";

// The same cases on each run (R13), so a red one is the change's and not chance's.
fc.configureGlobal({ seed: 20261229 });

let JSDOM = null;
try {
  JSDOM = createRequire(new URL("../prototype/oracle/package.json", import.meta.url))("jsdom").JSDOM;
} catch {
  // Not installed: windowOr says what that means here.
}

/** Whether the window is here to borrow: under CI a missing jsdom fails, on a checkout of one's own the test stays aside. */
function windowOr(t) {
  if (JSDOM) return true;
  const why = "the oracle's jsdom is not installed here (npm ci --ignore-scripts in prototype/oracle)";
  if (process.env.CI) assert.fail(why + ", and under CI these tests must run");
  t.skip(why);
  return false;
}

/** Words, marks and markup side by side, as an attack or a slip puts them. */
const PARTS = ["a", "b", " ", "\n", "<script>", "</p>", "<img src=x onerror=alert(1)>", '"', "'", "&", "&lt;", "`", "```", "**", "*", "_", "[", "](", ")", "https://a.example/", "http://a", "javascript:alert(1)", '" onclick="', "# ", "> ", "- ", "1. ", "\u0000", "0"];
const some = (n) => fc.array(fc.oneof({ weight: 6, arbitrary: fc.constantFrom(...PARTS) }, fc.string()), { maxLength: n }).map((xs) => xs.join(""));
/** A link, whose words and address hold any of them. */
const link = fc.tuple(some(3), fc.constantFrom("https://a.example/", "http://a", "javascript://a", ""), some(3)).map(([words, at, rest]) => `[${words}](${at}${rest})`);
const marked = fc.array(fc.oneof(some(12), link), { maxLength: 6 }).map((xs) => xs.join(""));

const KNOWN = new Set(["P", "BR", "PRE", "CODE", "UL", "OL", "LI", "BLOCKQUOTE", "H3", "H4", "STRONG", "EM", "A"]);

test("whatever a text holds, its page has the known elements alone, and only links to the web have an attribute", (t) => {
  if (!windowOr(t)) return;
  const d = new JSDOM("<!doctype html><body></body>").window.document;
  let links = 0;
  fc.assert(
    fc.property(marked, (text) => {
      const box = d.createElement("div");
      box.innerHTML = md(text);
      for (const e of box.querySelectorAll("*")) {
        assert.ok(KNOWN.has(e.tagName), e.tagName);
        if (e.tagName !== "A") assert.deepEqual(e.getAttributeNames(), []);
        else {
          links++;
          assert.deepEqual(e.getAttributeNames(), ["href", "target", "rel"]);
          assert.match(e.getAttribute("href"), /^https?:\/\//);
          assert.equal(e.getAttribute("rel"), "noopener noreferrer");
        }
      }
    }),
    { numRuns: 3000 },
  );
  assert.ok(links > 100, "many of them had links: " + links);
});

test("a text with no marks comes out as it was written", (t) => {
  if (!windowOr(t)) return;
  const d = new JSDOM("<!doctype html><body></body>").window.document;
  const words = fc.array(fc.constantFrom("a", "B", "7", "<", ">", "&", '"', "'", "/", ",", "ä", "🙂"), { minLength: 1, maxLength: 30 }).map((xs) => "x" + xs.join(""));
  fc.assert(
    fc.property(words, (text) => {
      const box = d.createElement("div");
      box.innerHTML = md(text);
      assert.equal(box.textContent, text);
      box.innerHTML = esc(text);
      assert.equal(box.textContent, text);
    }),
  );
});

test("an age is said in the same unit in both forms, and what is to come is now", () => {
  const now = 1_800_000_000_000;
  const unit = (s) => (/now/.test(s) ? "now" : s.replace(/^\d+ ?/, "")[0]);
  fc.assert(
    fc.property(fc.integer({ min: -1_000_000, max: 100_000_000 }), (seconds) => {
      const at = now - seconds * 1000;
      assert.equal(unit(ago(at, now)), unit(short(at, now)));
      assert.equal(ago(at, now), ago(at / 1000, now), "seconds or milliseconds");
      if (seconds <= 0) assert.equal(ago(at, now), "just now");
    }),
  );
  fc.assert(fc.property(fc.integer({ min: 0, max: 4_000_000_000_000 }), (at) => assert.equal(ms(ms(at)) >= ms(at), true)));
});

test("a release's number has no space, a size has one of three units, and no address throws", () => {
  fc.assert(
    fc.property(fc.string(), fc.nat(), fc.oneof(fc.webUrl(), fc.string()), (title, bytes, url) => {
      assert.ok(!minor(title).includes(" ") && title.startsWith(minor(title)));
      assert.match(sizeOf(bytes), /^\d+(\.\d)? (B|KB|MB)$/);
      const name = repoName(url);
      assert.ok(name === null || (name !== "" && !name.includes("/")));
    }),
  );
  fc.assert(fc.property(fc.stringMatching(/^[a-z0-9]{1,9}$/), fc.nat(), (repo, n) => assert.equal(repoName(`https://host.example/owner/${repo}/issues/${n}`), repo)));
});
