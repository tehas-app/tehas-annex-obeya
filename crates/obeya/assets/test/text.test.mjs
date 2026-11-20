import { test } from "node:test";
import assert from "node:assert/strict";
import { ago, chatKind, chatState, chatTitle, fileLabel, minor, ms, ordinal, repoName, segs, short, sizeOf, words } from "../obeya-text.js";

const H = 3600e3;

test("ages, long and short, from seconds or milliseconds", () => {
  const now = 1e12 + 100 * H;
  assert.equal(ago(now, now), "just now");
  assert.equal(ago(now - 5 * 60e3, now), "5 min ago");
  assert.equal(ago(now - 3 * H, now), "3 h ago");
  assert.equal(ago(now - 24 * H, now), "1 day ago");
  assert.equal(ago(now - 72 * H, now), "3 days ago");
  assert.equal(short(now - 5 * 60e3, now), "5m");
  assert.equal(short(now - 49 * H, now), "2 d");
  assert.equal(ms(1700000000), 1700000000000);
});

test("words for a ticket", () => {
  assert.equal(words({ stage: "build" }), "in progress");
  assert.equal(words({ stage: "review", kind: "not_ready" }), "waiting for your go-ahead");
  assert.equal(words({ stage: "stop", kind: "question" }), "waiting on you");
});

test("small helpers", () => {
  assert.deepEqual([1, 2, 3, 4, 11, 12, 13, 21].map(ordinal), ["1st", "2nd", "3rd", "4th", "11th", "12th", "13th", "21st"]);
  assert.equal(minor("0.9 Ripeä Ilves"), "0.9");
  assert.equal(sizeOf(2048), "2 KB");
});

test("a chat's title and kind", () => {
  const c = { cid: "x", helper: "Apila", title: "Dark mode", kind: "epic", ticket: 421, draft: "none", filed: null };
  assert.equal(chatTitle(c), "#421 Dark mode");
  assert.deepEqual(chatKind(c), ["Epic", "obeya-k-epic"]);
  assert.equal(chatTitle({ ...c, kind: "wizard", title: null }), "New chat");
});

test("the filing press counts what it files", () => {
  // A new idea files its parent with the ticked sub-tickets.
  assert.equal(fileLabel(null, 3), "File 4 tickets");
  assert.equal(fileLabel(null, 0), "File the ticket");
  // Sub-tickets that join an epic file no parent.
  assert.equal(fileLabel(430, 3), "File 3 tickets");
  assert.equal(fileLabel(430, 2), "File 2 tickets");
  assert.equal(fileLabel(430, 1), "File the ticket");
  assert.equal(fileLabel(430, 0), "File the ticket");
});

test("a chat whose sub-tickets joined an epic is filed into it", () => {
  const c = { cid: "x", helper: "Apila", title: "Search", kind: "wizard", ticket: null, draft: "filed", filed: 430 };
  assert.equal(chatState(c), "Filed #430");
  assert.equal(chatState({ ...c, joined: true }), "Filed into #430");
});

test("a release as a bar", () => {
  assert.deepEqual(segs([{ stage: "ship" }, { stage: "build" }, { stage: "review" }, { stage: "stop" }]).map(([, n]) => n), [1, 2, 0, 1]);
});

test("the repository by the wordmark, from a ticket's address", () => {
  assert.equal(repoName("https://github.com/acme/acme-web/issues/427"), "acme-web");
  assert.equal(repoName("https://example.com/acme/acme-web/pull/461"), "acme-web");
  // An address that names no repository, or no address: none, so the
  // factory's name stays.
  for (const u of ["https://example.com/acme", "https://example.com/", "not an address", "", undefined]) assert.equal(repoName(u), null, String(u));
});
