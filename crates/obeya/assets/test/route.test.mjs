import { test } from "node:test";
import assert from "node:assert/strict";
import { at, baseOf, chatAt, href, parse } from "../obeya-route.js";

const round = (s) => href(parse(s));

test("every view's address reads back as itself", () => {
  for (const s of ["/", "/c/k7m2q9x4a", "/t/431", "/t/431?view=ticket", "/t/431?view=milestones&plan=auto", "/?view=commands",
    "/t/431?list=tasks&sort=title&dir=asc&filter=wizard", "/?list=stage&stage=review&sort=title&dir=desc&filter=dark",
    "/?list=release&release=next&sort=n&dir=asc", "/?list=search&in=chats&sort=at&dir=asc&q=track", "/c/sb9x4tk3q?q=slow", "/t/427#m-3"]) {
    assert.equal(round(s), s);
  }
});

test("unknown keys and values drop out", () => {
  assert.equal(round("/t/431?view=nothing&x=1"), "/t/431");
  assert.equal(round("/?plan=auto"), "/");
  assert.equal(round("/?list=stage&stage=nope"), "/");
  assert.equal(round("/?list=stage&stage=idea"), "/?list=stage&stage=idea");
  assert.equal(round("/?list=stage&stage=proto"), "/");
  assert.equal(round("/?list=search&in=chats"), "/");
  assert.equal(round("/?list=release&release=later"), "/?list=release&release=all");
  assert.equal(round("/t/0"), "/c/");
  assert.equal(round("/t/0431"), "/c/");
});

test("a search's list without a group names one's chats", () => {
  assert.equal(parse("/?list=search&q=track").list?.in, "chats");
  assert.equal(parse("/?list=search&in=tickets&q=track").list?.in, "tickets");
  assert.equal(parse("/?list=search&in=nope&q=track").list?.in, "chats");
});

test("search words and filters are encoded", () => {
  assert.equal(round("/?q=dark%20mode"), "/?q=dark%20mode");
  assert.equal(parse("/?q=a+b").q, "a b");
  assert.equal(parse("/?q=%E0%A4%A").q, "");
});

test("a line of a chat, and nothing else after #", () => {
  assert.equal(parse("/t/427#m-3").m, 3);
  assert.equal(parse("/t/427#other").m, null);
});

test("reads the served path under the base, and the prototype's hash form", () => {
  assert.deepEqual(at({ pathname: "/f/acme-web/t/431", search: "?view=ticket", hash: "" }, "/f/acme-web").chat, { n: 431 });
  assert.equal(at({ pathname: "/f/acme-web/", search: "", hash: "" }, "/f/acme-web").chat, null);
  assert.equal(at({ pathname: "/index.html", search: "", hash: "#/c/k7m2q9x4a?view=ticket" }, "/f/x").view, "ticket");
});

test("a factory's base, and a chat's and a ticket's own address under it", () => {
  assert.equal(baseOf("acme-web"), "/f/acme-web");
  assert.equal(chatAt("/f/acme-web", { n: 431 }), "/f/acme-web/t/431");
  assert.equal(chatAt("/f/acme-web", { cid: "k7m2q9x4a" }), "/f/acme-web/c/k7m2q9x4a");
  assert.equal(chatAt("", { n: 427 }), "/t/427");
  assert.deepEqual(at({ pathname: chatAt(baseOf("acme-web"), { n: 431 }), search: "", hash: "" }, baseOf("acme-web")).chat, { n: 431 });
});
