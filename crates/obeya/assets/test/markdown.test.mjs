import { test } from "node:test";
import assert from "node:assert/strict";
import { render } from "../obeya-markdown.js";

const refs = { base: "/f/acme-web", ticket: (n) => ({ 427: "Wizard keeps answers", 432: "Search box" })[n], chat: (c) => (c === "dk4m6de2h" ? { helper: "Mustikka", title: "Dark mode" } : null) };

test("the oracle's message: strong, inline code, a block, markup as text, a ticket link", () => {
  const h = render("**Bold** with `code`, see #427\n\n```\nlet x = 1;\n```\n<script>alert(1)</script>", refs);
  assert.match(h, /<p><strong>Bold<\/strong> with <code>code<\/code>, see <a class="obeya-ref-chip obeya-ticket" href="\/f\/acme-web\/t\/427"/);
  assert.match(h, /<pre><code>let x = 1;<\/code><\/pre>/);
  assert.match(h, /&lt;script&gt;alert\(1\)&lt;\/script&gt;/);
  assert.doesNotMatch(h, /<script/);
});

test("nothing is formatted inside inline code", () => {
  const h = render("Keep `**this**` as it is, and *this* too");
  assert.match(h, /<code>\*\*this\*\*<\/code>/);
  assert.match(h, /<em>this<\/em>/);
});

test("own chats link, another person's chat and unknown tickets stay text", () => {
  // bq7k4m9x2 has a chat id's form but is not the person's: the lookup
  // refuses it. j1i2j3123 is not in the form at all.
  const h = render("See Mustikka#dk4m6de2h and #bq7k4m9x2 and #j1i2j3123 and #999", refs);
  assert.match(h, /<a class="obeya-ref-chip obeya-joined" href="\/f\/acme-web\/c\/dk4m6de2h" title="Dark mode"><span class="obeya-rc-bot">Mustikka<\/span>#dk4m6de2h<\/a>/);
  assert.match(h, /and #bq7k4m9x2 and #j1i2j3123 and/);
  assert.doesNotMatch(h, /bq7k4m9x2"|j1i2j3123"/);
  assert.match(h, /and #999<\/p>/);
});

test("no link inside code or another link", () => {
  assert.match(render("`#427`", refs), /<code>#427<\/code>/);
  assert.match(render("[#427](https://x.test/a)", refs), /<a href="https:\/\/x.test\/a" target="_blank" rel="noopener noreferrer">#427<\/a>/);
});

test("links are http and https only", () => {
  assert.doesNotMatch(render("[x](javascript:alert(1))"), /<a /);
});

test("blocks: lists, quotes, headings", () => {
  assert.equal(render("- a\n- b"), "<ul><li>a</li><li>b</li></ul>");
  assert.equal(render("1. a\n2) b"), "<ol><li>a</li><li>b</li></ol>");
  assert.equal(render("> q\n> r"), "<blockquote>q<br>r</blockquote>");
  assert.equal(render("# One\n### Three"), "<h3>One</h3><h4>Three</h4>");
  assert.equal(render("a\nb\n\nc"), "<p>a<br>b</p><p>c</p>");
});

test("a leading command is marked only when asked", () => {
  assert.match(render("/check now", { cmd: true }), /^<p><span class="obeya-cmd-chip">\/check<\/span> now<\/p>$/);
  assert.equal(render("/check now"), "<p>/check now</p>");
});

test("with links off, a link is the text written", () => {
  assert.equal(render("[x](https://x.test/a_b_c)", { links: false }), "<p>[x](https://x.test/a_b_c)</p>");
  assert.match(render("#427 [x](https://x.test)", { ticket: () => "T", links: false }), /obeya-ref-chip[^]*\[x\]\(https:\/\/x\.test\)<\/p>$/);
});
