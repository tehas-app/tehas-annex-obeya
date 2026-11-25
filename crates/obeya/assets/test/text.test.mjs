import { test } from "node:test";
import assert from "node:assert/strict";
import { viewOf } from "../obeya-answers.js";
import { CHANGE, SENT, STAGES, aboutTicket, ago, asks, chatKind, chatState, chatTitle, closing, fileLabel, frozenAs, holding, inReview, isCurrent, isEpic, isNext, isWizard, minor, ms, planning, replying, repoName, segs, shipped, short, sizeOf, ticketPresses, words, working } from "../obeya-text.js";

const H = 3600e3;
/** Industry's view as the page reads it (obeya-answers.js). @param {any} v */
const read = (v) => viewOf(v, v.issue || 0).view;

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
  assert.equal(words({ stage: "idea", kind: "not_ready" }), "waiting for your go-ahead");
  assert.equal(words({ stage: "idea" }), "not in line yet");
  assert.equal(words({ stage: "stop", kind: "question" }), "waiting on you");
});

test("small helpers", () => {
  assert.equal(minor("0.9 Ripeä Ilves"), "0.9");
  assert.equal(sizeOf(2048), "2 KB");
});

test("a chat's title and kind", () => {
  const c = { cid: "x", helper: "Apila", title: "Dark mode", kind: "epic", ticket: 421, draft: "none", filed: null };
  assert.equal(chatTitle(c), "#421 Dark mode");
  assert.deepEqual(chatKind(c), ["Epic", "obeya-k-epic"]);
  assert.equal(chatTitle({ ...c, kind: "wizard", title: null }), "New chat");
  assert.equal(chatTitle(undefined), "New chat");
  assert.deepEqual(["wizard", "ticket", "epic", "other"].map((kind) => [isWizard({ kind }), aboutTicket({ kind }), isEpic({ kind })]),
    [[true, false, false], [false, true, false], [false, false, true], [false, false, false]]);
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
  // A ticket at Idea waits on someone, its go-ahead (D22).
  assert.deepEqual(segs([{ stage: "idea" }]).map(([, n]) => n), [0, 0, 0, 1]);
  assert.deepEqual([STAGES[0], CHANGE.idea, STAGES.length], [["idea", "Idea"], "Idea", 7]);
});

test("the repository by the wordmark, from a ticket's address", () => {
  assert.equal(repoName("https://github.com/acme/acme-web/issues/427"), "acme-web");
  assert.equal(repoName("https://example.com/acme/acme-web/pull/461"), "acme-web");
  // An address that names no repository, or no address: none, so the
  // factory's name stays.
  for (const u of ["https://example.com/acme", "https://example.com/", "not an address", "", undefined]) assert.equal(repoName(u), null, String(u));
});

test("an answer by a plugin (D34): the question's presses stay open, none reads sent", () => {
  const BOT = "tehas-acme[bot]", plugin = { name: "audit", commit: "0123456" };
  const answers = [{ label: "Per account", choice: "option:1" }, { label: "Per internet address", choice: "option:2" }];
  const view = { actions: [{ kind: "hold", enabled: true, why: null }], question: { answers, why: null }, pending: null,
    logbook: [{ id: "a", at: 0, who: BOT, kind: "answer", how: "plugin", by: BOT, plugin, text: "Per account." }],
    chat: [{ id: 1, at: 0, kind: "press", who: BOT, how: "plugin", by: BOT, plugin, text: "Answered: Per account" }] };
  const p = ticketPresses(read(view), 418, false, {});
  assert.deepEqual(p.question, answers.map((a) => ({ label: a.label, choice: a.label, sent: false, busy: false, why: null })));
  assert.deepEqual(p.actions.map((a) => [a.label, a.sent, a.enabled]), [["Hold", false, true]]);
  assert.equal(p.stale, null);
});

test("a press the factory has not acted on reads as sent on its own button, until it is stale (D16, D26)", () => {
  const actions = [{ kind: "hold", enabled: true, why: null }, { kind: "reply", enabled: true, why: null }, { kind: "close", enabled: true, why: null }];
  const BOTH = [{ label: "Update this issue", choice: "update" }, { label: "End this planning session", choice: "end" }];
  const view = (pending, answers) => ({ actions, question: { answers, why: null }, pending });
  // Nothing waits: industry's presses, the question's answers by their labels and Reply to the planner.
  let p = ticketPresses(read(view(null, BOTH)), 443, false, {});
  assert.deepEqual(p.actions.map((a) => a.label), ["Hold", "Reply to the planner"]);
  assert.deepEqual(p.question.map((q) => [q.label, q.choice]), [["Update this issue", "Update this issue"], ["End this planning session", "End this planning session"]]);
  assert.equal(p.stale, null);
  // An answer waits by its word: its button, found by the word, reads sent and is off; the other stays on.
  p = ticketPresses(read(view({ kind: "answer", choice: "end", by: "alice", at: 0, stale: false }, BOTH)), 443, false, {});
  assert.deepEqual(p.question, [{ label: "Update this issue", choice: "Update this issue", sent: false, busy: false, why: null },
    { label: SENT, choice: "End this planning session", sent: true, busy: false, why: null }]);
  assert.equal(p.actions.find((a) => a.kind === "reply").enabled, true);
  // A label is never matched as the word, and a label without a word is not offered.
  p = ticketPresses(read(view({ kind: "answer", choice: "End this planning session", by: "alice", at: 0, stale: true }, [...BOTH, { label: "Adopt all" }, { label: "Adopt none", choice: "" }])), 443, false, {});
  assert.deepEqual(p.question.map((q) => q.label), ["Update this issue", "End this planning session"]);
  assert.equal(p.stale, "The factory has not acted on your answer yet. It can be sent again.");
  // A word Obeya cannot send is not offered either, and an answer waiting by one is "your answer".
  p = ticketPresses(read(view({ kind: "answer", choice: "text", by: "alice", at: 0, stale: true }, [...BOTH, { label: "Say more", choice: "text" }, { label: "Zero", choice: "option:0" },
    { label: "Padded", choice: "option:01" }, { label: "Too far", choice: "option:4294967296" }, { label: "Shout", choice: "End" }, { label: "Third", choice: "option:3" }])), 443, false, {});
  assert.deepEqual(p.question.map((q) => q.label), ["Update this issue", "End this planning session", "Third"]);
  assert.equal(p.stale, "The factory has not acted on your answer yet. It can be sent again.");
  p = ticketPresses(read(view({ kind: "answer", choice: "update", by: "alice", at: 0, stale: true }, BOTH)), 443, false, {});
  assert.equal(p.stale, "The factory has not acted on the answer “Update this issue” yet. It can be sent again.");
  assert.ok(p.question.every((q) => !q.sent));
  // A reply waits: its own button reads sent and is off.
  p = ticketPresses(read(view({ kind: "reply", choice: null, by: "alice", at: 0, stale: false }, BOTH.slice(0, 1))), 443, false, {});
  const r = p.actions.find((a) => a.kind === "reply");
  assert.equal(r.label, SENT);
  assert.equal(r.enabled, false);
  assert.equal(p.question[0].label, "Update this issue");
  // Stale: on again, and said plainly.
  p = ticketPresses(read(view({ kind: "reply", choice: null, by: "alice", at: 0, stale: true }, [])), 443, false, {});
  assert.equal(p.actions.find((a) => a.kind === "reply").label, "Reply to the planner");
  assert.equal(p.actions.find((a) => a.kind === "reply").enabled, true);
  assert.equal(p.stale, "The factory has not acted on your reply to the planner yet. It can be sent again.");
  // No question waits: none is offered.
  p = ticketPresses(read({ actions, question: null }), 443, true, {});
  assert.equal(p.question, null);
  assert.equal(p.actions.find((a) => a.kind === "hold").enabled, false);
});

test("the stage, slot and press words are read here, each by its word alone", () => {
  for (const [k] of STAGES) {
    assert.equal(shipped(k), k === "ship", k);
    assert.equal(inReview(k), k === "review", k);
    assert.equal(planning(k), k === "plan", k);
    assert.equal(working(k), k === "plan" || k === "build", k);
  }
  assert.deepEqual(["plan", "build", "queue", "other"].map(frozenAs), ["planned", "built", "epic", "epic"]);
  for (const f of [shipped, inReview, planning, working, isCurrent, isNext]) assert.equal(f(undefined), false);
  assert.deepEqual(["current", "next", "backlog", null].map((x) => [isCurrent(x), isNext(x)]), [[true, false], [false, true], [false, false], [false, false]]);
  const kinds = ["hold", "reply", "close", "release", "start", "retry", "top", "plan", "refine", "answer"];
  assert.deepEqual(kinds.filter((kind) => asks({ kind })), ["hold", "reply", "close"]);
  assert.deepEqual([closing, holding, replying].map((f) => kinds.filter((kind) => f({ kind }))), [["close"], ["hold"], ["reply"]]);
});
