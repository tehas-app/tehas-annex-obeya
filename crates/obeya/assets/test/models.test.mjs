import { test } from "node:test";
import assert from "node:assert/strict";
import { model as side } from "../obeya-side.model.js";
import { model as listOf } from "../obeya-list.model.js";
import { model as search, mark } from "../obeya-search.model.js";
import { model as composer, suggest } from "../obeya-composer.model.js";
import { model as chat, presses, progress, stages } from "../obeya-chat.model.js";
import { PRESSES_UNREAD, approveOf, dropOf, landing, model as boardOf, pressOf, refuses, rollSays, soundOffer, soundRoll } from "../obeya-board.model.js";
import { model as mega } from "../obeya-mega.model.js";
import { model as topbar } from "../obeya-topbar.model.js";
import { model as ticket } from "../obeya-ticket.model.js";
import { model as dock } from "../obeya-dock.model.js";
import { model as commands } from "../obeya-commands.model.js";
import { logOf, model as logbook } from "../obeya-log.model.js";
import { fold, width } from "../obeya-columns.js";
import { DOWN, PULLS_UNREAD, closeReasons, closedOf, closedStages, otherWord, planOf, planSaid, stageNameOf, words } from "../obeya-text.js";
import { rest } from "../obeya-fit.js";
import { RELEASES, factory, plannedOf, viewOf } from "../obeya-answers.js";
import { leftOutOf } from "../obeya-store.js";

const NOW = 1_800_000_000_000, H = 3600e3;
/** The person's zone, day, hour and order, fixed: UTC, a date in its own words, nine in the morning, no stamp parsed, and English words in English order. @type {import("../obeya-types").Local} */
const Z = { zone: () => 0, date: (t) => "the day of " + t, hour: 9, stamp: () => null, compare: new Intl.Collator("en").compare };
/** The board's model as the page calls it, at the page's clock and with Local, here 0 and Z unless a test gives its own. @param {any} s @param {unknown} [p] @param {number} [now] @param {import("../obeya-types").Local} [z] */
const board = (s, p = {}, now = 0, z = Z) => boardOf(s, p, now, z);
/** The list's model as the page calls it, with Local, Z unless a test gives its own. @param {any} s @param {unknown} [p] @param {number} [now] @param {import("../obeya-types").Local} [z] */
const list = (s, p = {}, now = NOW, z = Z) => listOf(s, p, now, z);
const T = (n, title, stage, more = {}) => ({ n, title, url: "https://t.test/" + n, author: "bea", stage, kind: "", says: "", urgent: false, frozen: stage === "plan" || stage === "build", pinned: false, epic: null, isEpic: false, parts: [], release: "next", hold: null, asked: false, ...more });
const tickets = [T(421, "Dark mode for the dashboard", "queue", { isEpic: true, parts: [424, 425] }), T(424, "Charts read in dark", "review", { epic: 421 }), T(425, "Remove the old wizard route", "review", { kind: "not_ready", epic: 421 }),
  T(431, "Index ticket titles", "stop", { release: "next" }), T(440, "Footer overlaps the chat", "build", { release: "current" }), T(409, "Labels", "ship"), T(457, "Faster first load", "queue", { release: "backlog" })];
const C = (cid, title, kind = "wizard", ticket = null, more = {}) => ({ cid, helper: "Apila", title, kind, ticket, draft: "none", filed: null, pinned: false, unread: null, busy: false, waiting: false, at: NOW - H, version: 1, ...more });
// Current is the latest release, which takes patches; next the one worked
// toward; then the backlog.
const releases = { basis: "b1", slots: [
  { slot: "current", title: "0.8 Hiljainen Hirvi", cap: null, units: [{ pin: { issue: 440 }, title: "Footer", frozen: true, tickets: [{ issue: 440, stage: "underway" }] }] },
  { slot: "next", title: "0.9 Ripeä Ilves", cap: 10, units: [{ pin: { epic: 421 }, title: "Dark mode for the dashboard", fixed: true, frozen: false, urgent: false, pinned: false, tickets: [{ issue: 424, stage: "review" }, { issue: 425, stage: "open" }] }, { pin: { issue: 409 }, title: "Labels", tickets: [{ issue: 409, stage: "finished" }] }, { pin: { issue: 431 }, title: "Index", tickets: [{ issue: 431, stage: "open", urgent: true }] }] },
  { slot: "backlog", title: "0.10 Kirkas Kettu", cap: null, units: [{ pin: { issue: 457 }, title: "Faster", tickets: [{ issue: 457, stage: "open" }] }] }] };
/** The releases before the first release tag: no current one yet. */
const first = { ...releases, slots: releases.slots.map((x) => (x.slot === "current" ? { ...x, title: null, units: [] } : x)) };
const raw = (p = {}) => ({ login: "alice", factory: "acme-web", base: "/f/acme-web", version: "0.36.1", attachments: false, canFile: true, phase: "ready", error: "", skew: 0,
  chats: [C("sb9x4tk3q", "Search box for tickets", "wizard", null, { waiting: true }), C("dk4m6de2h", "Dark mode for the dashboard", "epic", 421, { pinned: true }), C("zz9x4tk3q", null)],
  pins: ["dk4m6de2h"], anchors: { tasks: true, milestones: false }, recent: [{ n: 431, at: NOW - 3 * H }, { n: 999, at: NOW }],
  needs: [{ kind: "stop", n: 431, text: "A paused ticket to look at" }, { kind: "decision", cid: "sb9x4tk3q", text: "A decision is waiting for you", at: NOW - H }],
  commands: [{ name: "new", text: "Start a new ticket", builtin: true, by: null, cid: null, shared: false }, { name: "check", text: "Check", by: "bobby", cid: "j1i2j3123", shared: true, builtin: false }, { name: "standup", text: "Standup", by: "alice", cid: null, shared: false, builtin: false }],
  tickets, readable: true, down: false, releases, cur: { cid: null, n: null, chat: null, lines: [], missing: false, loading: false, found: null },
  view: null, mega: null, tab: "chats", sheet: null, list: null, listQ: "", listHits: null, q: "", hits: null, searching: false, folded: false, busy: {}, uploads: [], ...p });
/** Industry's view as the page reads it (obeya-answers.js). @param {any} v */
const read = (v) => viewOf(v, v.issue).view;
/** The state as the models take it: the releases, a view and a plan written as industry answers them, read as the page reads them. */
const state = (p = {}) => {
  const s = raw(p);
  return { ...s, releases: s.releases && factory(null, s.releases).releases, view: s.view && read(s.view), sheet: s.sheet && s.sheet.plan ? { ...s.sheet, plan: plannedOf(s.sheet.plan) } : s.sheet };
};

test("side: lists named and ticket chats, hides a reminder of the chat in view", () => {
  const m = side(state(), {}, NOW);
  assert.deepEqual(m.chats.map((c) => c.cid), ["sb9x4tk3q", "dk4m6de2h"]);
  assert.equal(m.needsN, 2);
  assert.ok(m.nudge);
  const here = side(state({ cur: { ...state().cur, cid: "sb9x4tk3q" } }), {}, NOW);
  assert.equal(here.needsN, 1);
  assert.equal(here.chats.length, 2);
  assert.deepEqual(m.recent.map((r) => r.n), [431]);
});

test("list: tasks by stage, then by title, and filtered", () => {
  const m = list(state({ list: { kind: "tasks", sort: "stage", dir: "asc" } }), {}, NOW);
  assert.deepEqual(m.rows.map((r) => r.cells[0]), ["#421", "#457", "#440", "#424", "#425", "#431", "#409"]);
  assert.equal(m.rows[0].cells[2].tag, "Queued");
  const t = list(state({ list: { kind: "tasks", sort: "title", dir: "asc", filter: "dark" } }), {}, NOW);
  assert.deepEqual(t.rows.map((r) => r.cells[1]), ["Charts read in dark", "Dark mode for the dashboard", "Remove the old wizard route"]);
});

test("list: words sorted in the order the page hands it, never the browser's", () => {
  // The model sorts by Local's compare alone: reversed, the titles come
  // back reversed, and Swedish puts Ä after Z where English puts it with A.
  const s = state({ tickets: [T(1, "Zebra crossing", "queue"), T(2, "Älv bridge", "queue"), T(3, "Arch", "queue")], list: { kind: "tasks", sort: "title", dir: "asc" } });
  const titles = (/** @type {import("../obeya-types").Local} */ z) => list(s, {}, NOW, z).rows.map((r) => r.cells[1]);
  assert.deepEqual(titles(Z), ["Älv bridge", "Arch", "Zebra crossing"]);
  assert.deepEqual(titles({ ...Z, compare: (a, b) => Z.compare(b, a) }), ["Zebra crossing", "Arch", "Älv bridge"]);
  assert.deepEqual(titles({ ...Z, compare: new Intl.Collator("sv").compare }), ["Arch", "Zebra crossing", "Älv bridge"]);
  // Numbers are not words: the ticket's number sorts as a number whatever the locale.
  assert.deepEqual(list({ ...s, list: { kind: "tasks", sort: "n", dir: "asc" } }, {}, NOW, { ...Z, compare: () => 0 }).rows.map((r) => r.cells[0]), ["#1", "#2", "#3"]);
});

test("list: a stage, a release, and every chat by age", () => {
  const r = list(state({ list: { kind: "stage", stage: "review", sort: "title", dir: "desc", filter: "dark" } }), {}, NOW);
  assert.deepEqual(r.rows.map((x) => x.cells[1]), ["Remove the old wizard route", "Charts read in dark"]);
  const rel = list(state({ list: { kind: "release", release: "current" } }), {}, NOW);
  assert.equal(rel.title, "0.8 Hiljainen Hirvi");
  assert.deepEqual(rel.rows.map((x) => x.cells[0]), ["#440"]);
  const ch = list(state({ list: { kind: "chats" } }), {}, NOW);
  assert.equal(ch.title, "All chats");
  assert.equal(ch.sort, "at");
});

test("list, mega and top bar: the releases' own sentence passes through unchanged, only a failed read is the unreadable one (OB-109)", () => {
  const server = factory(null, { error: "Industry is planning the releases." }).releasesError;
  assert.equal(server, "Industry is planning the releases.");
  for (const said of [server, "The releases are not made yet."]) {
    const p = { releases: null, releasesError: said };
    for (const release of ["all", "next"]) assert.equal(list(state({ ...p, list: { kind: "release", release } }), {}, NOW).down, said, release);
    assert.equal(mega(state({ ...p, mega: "milestones" }), {}, NOW).none, said);
    const b = topbar(state(p));
    assert.equal(b.tag, "Unreadable");
    assert.equal(b.title, said);
    assert.equal(b.label, "Milestones. " + said);
  }
  // Tickets whose places could not be read are a failed read whatever the releases say.
  assert.equal(list(state({ placesUnread: true, list: { kind: "release", release: "all" } }), {}, NOW).down, "The releases cannot be read now.");
});

test("mega and top bar: releases that cannot be read are said so, never waited for (OB-109)", () => {
  const said = "The releases cannot be read now.", gone = { releases: null, releasesError: factory(null, RELEASES[503]({})).releasesError };
  const ms = mega(state({ ...gone, mega: "milestones" }), {}, NOW);
  assert.equal(ms.ready, true);
  assert.equal(ms.none, said);
  const b = topbar(state(gone));
  assert.equal(b.tag, "Unreadable");
  assert.equal(b.word, "");
  assert.equal(b.label, "Milestones. " + said);
  assert.equal(b.title, said);
  // A factory that plans none keeps industry's words; read whole, the releases as before.
  assert.equal(mega(state({ releases: null, noReleases: "None planned.", mega: "milestones" }), {}, NOW).none, "None planned.");
  assert.equal(mega(state({ mega: "milestones" }), {}, NOW).none, undefined);
  assert.equal(topbar(state()).tag, "0.8");
  assert.equal(topbar(state()).word, "Current ");
});

test("board: releases that cannot be read are said so, the factory only when it cannot be read (OB-117)", () => {
  const said = "The releases cannot be read now.", sheet = { kind: "milestones" };
  for (const releasesError of [factory(null, RELEASES[503]({})).releasesError, factory(null, RELEASES[502]({ error: "Busy." })).releasesError]) {
    const b = board(state({ releases: null, releasesError, sheet }));
    assert.deepEqual([b.error, b.loading, b.cols], [said, false, undefined]);
  }
  assert.equal(board(state({ readable: false, releases: null, releasesError: factory(null, RELEASES[503]({})).releasesError, sheet })).error, "Cannot read the factory now.");
  assert.equal(board(state({ releases: null, releasesError: "", sheet })).loading, true);
  // The server's own sentence, and releases not made yet, are said as they are.
  for (const releasesError of [factory(null, { error: "The releases are being rebuilt." }).releasesError, factory(null, null).releasesError]) {
    assert.ok(releasesError && releasesError !== said);
    assert.equal(board(state({ releases: null, releasesError, sheet })).error, releasesError);
  }
});

test("list: tickets by release whose releases cannot be read say so, never a placeholder or no release (OB-109)", () => {
  const said = "The releases cannot be read now.", none = factory(null, RELEASES[503]({ error: "The releases cannot be read just now." }));
  for (const release of ["all", "current"]) {
    // The releases' read failed, and the tickets read beside them say so too.
    for (const p of [{ releases: null, releasesError: none.releasesError }, { placesUnread: true }]) {
      const m = list(state({ ...p, list: { kind: "release", release } }), {}, NOW);
      assert.equal(m.down, said, release);
      assert.deepEqual(m.rows, [], release);
      assert.equal(m.sub, "", release);
      assert.equal(m.title, release === "all" ? "Tickets by release" : "Current", release);
    }
  }
  // Read whole, it lists by release as before; unreadable tickets are the factory's words.
  assert.equal(list(state({ list: { kind: "release", release: "all" } }), {}, NOW).down, "");
  assert.equal(list(state({ tickets: null, readable: false, releases: null, releasesError: none.releasesError, list: { kind: "release", release: "all" } }), {}, NOW).down, DOWN);
});

test("list and top bar: a factory that plans no releases says so in industry's words, never a placeholder (OB-120)", () => {
  const said = factory(null, RELEASES[404]({ error: "This factory plans no releases.", planned: false })).noReleases;
  const none = { releases: null, releasesError: "", noReleases: said };
  assert.equal(said, "This factory plans no releases.");
  for (const release of ["all", "current"]) {
    const m = list(state({ ...none, list: { kind: "release", release } }), {}, NOW);
    assert.equal(m.down, said, release);
    assert.deepEqual(m.rows, [], release);
    assert.equal(m.sub, "", release);
  }
  const b = topbar(state(none));
  assert.equal(b.tag, "–");
  assert.equal(b.label, "Milestones. " + said);
  assert.equal(b.title, said);
  // Unreadable tickets are the factory's words, not the plan's.
  assert.equal(list(state({ ...none, tickets: null, readable: false, list: { kind: "release", release: "all" } }), {}, NOW).down, DOWN);
  // None planned comes first; a failed read cannot be read; the server's own sentence passes through.
  for (const [releasesError, says] of [[DOWN, "The releases cannot be read now."], ["The releases are not made yet.", "The releases are not made yet."]]) {
    assert.equal(list(state({ ...none, releasesError, list: { kind: "release", release: "all" } }), {}, NOW).down, said, says);
    const p = { releases: null, releasesError, noReleases: "" };
    assert.equal(list(state({ ...p, list: { kind: "release", release: "all" } }), {}, NOW).down, says);
    assert.equal(topbar(state(p)).label, "Milestones. " + says);
    assert.equal(topbar(state({ ...p, noReleases: said })).label, "Milestones. " + said);
  }
});

test("search: marks the match, and names the release and the chat", () => {
  assert.deepEqual(mark("Faster first load of the console", "load"), ["Faster first ", "load", " of the console"]);
  assert.deepEqual(mark("plain", "zzz"), ["plain", "", ""]);
  const m = search(state({ q: "slow", hits: { tickets: [{ kind: "ticket", n: 457, title: "Faster first load", stage: "queue", release: "backlog", related: true }], messages: [{ kind: "message", cid: "dk4m6de2h", seq: 3, title: "#421 Dark mode", who: "@alice", snippet: "on track", at: NOW, related: false }] } }), {}, NOW);
  assert.equal(m.tickets[0].where, "0.10 Kirkas Kettu · waiting its turn");
  assert.ok(m.tickets[0].related);
  assert.match(m.messages[0].where, /^@alice in #421 Dark mode/);
});

test("search: one's own chats list above the tickets, exact ones first in each", () => {
  const T = (n, related) => ({ kind: "ticket", n, title: "Wizard " + n, stage: "queue", release: "backlog", related });
  const M = (seq, related) => ({ kind: "message", cid: "sb9x4tk3q", seq, title: "Search box for tickets", who: "@alice", snippet: "the wizard", at: NOW, related });
  const m = search(state({ q: "wizard", hits: { tickets: [T(1, true), T(2, false)], messages: [M(1, true), M(2, false)] } }), {}, NOW);
  assert.deepEqual(m.groups.map((g) => [g.title, g.kind]), [["In your chats", "chats"], ["Tickets", "tickets"]]);
  assert.deepEqual(m.groups[0].hits.map((x) => [x.seq, x.related]), [[2, false], [1, true]]);
  assert.deepEqual(m.groups[1].hits.map((x) => [x.n, x.related]), [[2, false], [1, true]]);
});

test("search: a hit names who said it as the server words it, in the results and the list", () => {
  const M = (seq, who) => ({ kind: "message", cid: "dk4m6de2h", seq, title: "#421 Dark mode", who, snippet: "on track", at: NOW, related: false });
  const hits = { tickets: [], messages: [M(1, "@alice"), M(2, "Lillukka"), M(3, "a note")] };
  assert.deepEqual(search(state({ q: "track", hits }), {}, NOW).messages.map((x) => x.where.split(" in ")[0]), ["@alice", "Lillukka", "a note"]);
  const l = list(state({ tickets: [], listQ: "track", listHits: hits, list: { kind: "search", in: "chats", sort: "who" } }), {}, NOW);
  if (!l.open) throw new Error("the list is open");
  assert.deepEqual(l.rows.map((r) => r.cells[1]), ["@alice", "a note", "Lillukka"]);
});

test("search: a hit with no word for who said it shows as unreadable, never undefined", () => {
  const M = (seq, who) => ({ kind: "message", cid: "dk4m6de2h", seq, title: "#421 Dark mode", ...(who === undefined ? {} : { who }), snippet: "on track", at: NOW, related: false });
  const hits = { tickets: [], messages: [M(1, undefined), M(2, ""), M(3, null), M(4, 7), M(5, "@alice")] };
  const said = stageNameOf({ stage: null });
  assert.equal(said, "Unreadable");
  assert.deepEqual(search(state({ q: "track", hits }), {}, NOW).messages.map((x) => x.where.split(" in ")[0]), [said, said, said, said, "@alice"]);
  const l = list(state({ tickets: [], listQ: "track", listHits: hits, list: { kind: "search", in: "chats", sort: "who" } }), {}, NOW);
  if (!l.open) throw new Error("the list is open");
  assert.deepEqual(l.rows.map((r) => r.cells[1]), ["@alice", said, said, said, said]);
});

test("search: a search that cannot be read is never nothing found", () => {
  const none = search(state({ q: "wizard", hits: { tickets: [], messages: [] } }), {}, NOW);
  assert.equal(none.down, false);
  assert.equal(none.searching, false);
  const down = search(state({ q: "wizard", hits: { tickets: [], messages: [], down: true } }), {}, NOW);
  assert.equal(down.down, true);
  assert.deepEqual([down.messages, down.tickets], [[], []]);
  assert.equal(search(state({ q: "wizard", hits: null, searching: true }), {}, NOW).down, false);
  const lost = { tickets: [], messages: [], down: true };
  for (const where of ["chats", "tickets"]) {
    const l = list(state({ tickets: [], listQ: "wizard", listHits: lost, list: { kind: "search", in: where } }), {}, NOW);
    assert.equal(l.down, "Search cannot be read just now.", where);
  }
  assert.equal(list(state({ tickets: [], listQ: "wizard", listHits: { tickets: [], messages: [] }, list: { kind: "search", in: "chats" } }), {}, NOW).down, "");
});

test("composer: commands with their source, and only one's own chats", () => {
  const m = composer(state());
  assert.equal(m.placeholder, "Tell me what you need, in your own words");
  const s = suggest("/ch", m);
  assert.deepEqual(s && s.items.map((x) => x.label + " " + x.src), ["/check from @bobby"]);
  const h = suggest("see #dk", m);
  assert.deepEqual(h && h.items.map((x) => x.label), ["Apila#dk4m6de2h"]);
  assert.equal(suggest("see #j1", m)?.items.length, 0);
  assert.deepEqual(suggest("#43", m)?.items.map((x) => x.label), ["#431"]);
  const fz = composer(state({ cur: { ...state().cur, cid: "x", n: 440, chat: C("x", "Footer", "ticket", 440) } }));
  assert.equal(fz.placeholder, "Ask how the work on #440 is going");
});

test("chat: the hour and the day are the person's own, as the page hands them", () => {
  assert.deepEqual([9, 12, 17, 18, 23].map((hour) => chat(state(), {}, NOW, { ...Z, hour }).hello.greet), ["Good morning", "Good afternoon", "Good afternoon", "Good evening", "Good evening"]);
  // NOW is 2027-01-15 08:00 UTC. Lines a day apart, then ones before
  // midnight UTC and the one after it, as each zone sees them.
  const D = 864e5, mid = NOW - 8 * H;
  /** @param {(t: number) => number} zone @param {number[]} ats */
  const days = (zone, ats = [mid - 3 * D, mid - D + H, mid - H, mid + H]) => {
    const lines = ats.map((at, i) => ({ seq: i + 1, at, who: "helper", text: "x" }));
    const m = chat(state({ cur: { cid: "c1", n: null, chat: { ...C("c1", "Builds"), at: mid - 3 * D }, lines, missing: false, loading: false, found: null } }), {}, NOW, { ...Z, zone });
    return { when: m.topic.when, days: m.lines.map((l) => l.day || "") };
  };
  /** A zone `east` hours from UTC, in getTimezoneOffset's minutes. @param {number} east */
  const at = (east) => () => -east * 60;
  assert.deepEqual(days(at(0)), { when: "the day of " + (mid - 3 * D), days: ["", "Yesterday", "", "Today"] });
  // Two hours east, the line an hour before midnight UTC is already today.
  assert.deepEqual(days(at(2)), { when: "the day of " + (mid - 3 * D), days: ["", "Yesterday", "Today", ""] });
  // Five hours west, the line an hour after midnight UTC is still yesterday,
  // and the one two days back has its date.
  assert.deepEqual(days(at(-5)), { when: "the day of " + (mid - 3 * D), days: ["", "the day of " + (mid - D + H), "Yesterday", ""] });
  // The clocks go forward at midnight UTC, from one hour east to two. A line
  // at 22:30 UTC is 23:30 local, yesterday, read with its own offset; read
  // with now's offset it would be 00:30, today.
  const cut = (/** @type {number} */ t) => (t < mid ? -60 : -120);
  assert.deepEqual(days(cut, [mid - 3 * D, mid - D + H, mid - 1.5 * H, mid + H]).days, ["", "Yesterday", "", "Today"]);
});

// OB-123: the hello asks after the next release by its minor only once the
// releases are read; while they load, cannot be read or none is planned it
// offers no such start, never a guess (hard rule 4).
test("chat: the hello's release start is the next release's, and only once it is read", () => {
  const hi = (/** @type {any} */ p) => chat(state(p), {}, NOW, Z).hello.release;
  assert.equal(hi({}), "How is 0.9 going?");
  assert.equal(hi({ releases: null, releasesError: "" }), null, "loading");
  assert.equal(hi({ releases: null, releasesError: DOWN }), null, "unread");
  assert.equal(hi({ placesUnread: true }), null, "places unread");
  assert.equal(hi({ releases: null, releasesError: "The releases are not made yet." }), null, "a server sentence");
  assert.equal(hi({ releases: null, releasesError: "", noReleases: "This factory plans no releases." }), null, "no releases");
  assert.equal(hi({ releases: { ...releases, slots: releases.slots.map((x) => (x.slot === "next" ? { ...x, title: null } : x)) } }), null, "a next release with no title");
});

test("chat: the greeting, then a ticket's progress and its lines", () => {
  const h = chat(state(), {}, NOW, Z);
  assert.equal(h.mode, "hello");
  assert.equal(h.hello.says, "Two things need you, and one ticket is being worked on.");
  assert.equal(h.hello.release, "How is 0.9 going?");
  const lines = [{ seq: 1, at: NOW, who: "person", text: "**Hi**" }, { seq: 2, at: NOW, who: "status", text: "Building has started.", status: { n: 431, from: "stop", to: "build", by: "person" } },
    { seq: 3, at: NOW, who: "helper", text: "Pick", choices: { offer: false, chosen: null, items: [{ id: "a", label: "An idea", enabled: true }] } }];
  const m = chat(state({ cur: { cid: "c1", n: 431, chat: C("c1", "Index ticket titles", "ticket", 431), lines, missing: false, loading: false, found: 3 } }), {}, NOW, Z);
  assert.equal(m.mode, "chat");
  assert.equal(m.progress.stages.length, 6);
  assert.deepEqual([m.progress.stages[0].name, m.progress.stages[0].mark], ["Idea", "done"]);
  assert.equal(m.progress.stages[3].mark, "stop");
  assert.equal(m.progress.frozen, null);
  assert.equal(m.progressOf, 431);
  // A ticket closed has left the open list: its progress is still about it,
  // read from its view (D15).
  const gone = chat(state({ tickets: [], cur: { cid: "c9", n: 999, chat: C("c9", "Gone", "ticket", 999), lines: [], missing: false, loading: false, found: null } }), {}, NOW, Z);
  assert.deepEqual([gone.progress, gone.progressOf], [null, 999]);
  assert.match(m.lines[0].html, /<strong>Hi<\/strong>/);
  assert.equal(m.lines[1].status.to, "Production");
  assert.ok(m.lines[2].choices.items[0].enabled);
  assert.deepEqual(stages(read({ progress: { stages: [{ key: "line", name: "In line", mark: "now", fact: { text: "2nd in line" } }], detail: { at: 0 } } }), "queue"), [{ key: "line", name: "In line", mark: "now", small: "2nd in line" }]);
  // Without a view, the line starts at Idea, done once the ticket is in line: six stages, no Prototype.
  assert.deepEqual(stages(null, "queue").map((x) => [x.key, x.name, x.mark]), [["idea", "Idea", "done"], ["line", "In line", "now"], ["plan", "Blueprint", "todo"], ["prod", "Production", "todo"], ["review", "Review", "todo"], ["ship", "Shipped", "todo"]]);
});

test("chat: a line of an unknown kind, or with blocks, is drawn as its text (D31)", () => {
  const blocks = [{ type: "chart", series: [1, 2] }];
  const lines = [{ seq: 1, at: NOW, who: "card", text: "Two **builds** this week.", blocks, later: { x: 1 } },
    { seq: 2, at: NOW, who: "helper", text: "Both passed.", blocks }];
  const m = chat(state({ cur: { cid: "c1", n: null, chat: C("c1", "Builds"), lines, missing: false, loading: false, found: null } }), {}, NOW, Z);
  assert.deepEqual(m.lines.map((v) => [v.who, v.text]), [["card", "Two **builds** this week."], ["helper", "Both passed."]]);
  assert.match(m.lines[0].html, /Two <strong>builds<\/strong> this week\./);
  assert.match(m.lines[1].html, /Both passed\./);
  // Nothing of the blocks is drawn before 2.1.
  for (const v of m.lines) assert.deepEqual(Object.keys(v).filter((k) => !["seq", "who", "key", "html", "text"].includes(k)), []);
});

test("chat: a millwright's open ask on the ticket shows its options in the chat (A15)", () => {
  const cur = { cid: "c1", n: 431, chat: C("c1", "Index ticket titles", "ticket", 431), lines: [], missing: false, loading: false, found: null };
  // The chat's own model has no view: the stages show from the ticket's row.
  const none = chat(state({ cur }), {}, NOW, Z);
  assert.equal(none.progress.ask, null);
  assert.deepEqual(none.progress, progress(state({ cur }), null));
  const ask = { question: "Merge or wait?", options: ["Merge", "Wait"], answers: true };
  const m = progress(state({ cur, busy: { "answer:431": true } }), read({ issue: 431, millwright: { ask, acts: [] } }));
  assert.equal(m.ask.question, "Merge or wait?");
  assert.deepEqual(m.ask.options.map((o) => o.text), ["Merge", "Wait"]);
  assert.ok(m.ask.options[0].busy);
  const other = progress(state({ cur }), read({ issue: 999, millwright: { ask, acts: [] } }));
  assert.equal(other.ask, null);
  // A comment of this person's would not be taken as the answer (B10): the
  // question shows, with nothing to press.
  const reader = progress(state({ cur }), read({ issue: 431, millwright: { ask: { ...ask, answers: false }, acts: [] } }));
  assert.equal(reader.ask.question, "Merge or wait?");
  assert.deepEqual(reader.ask.options, []);
});

test("chat: an offer to add a point to the ticket's text shows the point before the press", () => {
  const items = [{ id: "c1", label: "Add to the ticket", enabled: true }, { id: "c2", label: "Not now", enabled: true }];
  const lines = [{ seq: 6, at: NOW, who: "helper", text: "Press Add to the ticket.", adds: { n: 431, point: "Keep the last words." }, choices: { offer: true, chosen: null, items } }];
  const cur = { cid: "c1", n: 431, chat: C("c1", "Index ticket titles", "ticket", 431), lines, missing: false, loading: false, found: null };
  const m = chat(state({ cur }), {}, NOW, Z);
  assert.deepEqual(m.lines[0].adds, { n: 431, point: "Keep the last words.", shaped: null });
  assert.ok(m.lines[0].choices.offer && m.lines[0].choices.items[0].enabled);
  // The factory cannot be read: the press is off, and the point still shows.
  const down = chat(state({ cur, readable: false }), {}, NOW, Z);
  assert.equal(down.lines[0].adds.point, "Keep the last words.");
  assert.ok(!down.lines[0].choices.items[0].enabled);
  const plain = chat(state({ cur: { ...cur, lines: [{ seq: 7, at: NOW, who: "helper", text: "Done." }] } }), {}, NOW, Z);
  assert.equal(plain.lines[0].adds, undefined);
});

test("chat: a change shown first cannot be pressed while the list marks its ticket or epic frozen, and says why (OB-103)", () => {
  const items = [{ id: "c1", label: "Change the ticket", enabled: true }, { id: "c2", label: "Not now", enabled: true }];
  const line = (n) => ({ seq: 8, at: NOW, who: "helper", text: "Press Change the ticket.", edit: { n, titleWas: "a", title: "a", was: "x", body: "y", state: "open" }, choices: { offer: true, chosen: null, items } });
  const cur = (n, lines) => ({ cid: "c1", n, chat: C("c1", "A ticket", "ticket", n), lines, missing: false, loading: false, found: null });
  const go = (p) => chat(state(p), {}, NOW, Z).lines[0].choices.items.map((it) => [it.label, it.enabled, it.why]);
  // Paused, it can be pressed.
  assert.deepEqual(go({ cur: cur(431, [line(431)]) }), [["Change the ticket", true, null], ["Not now", true, null]]);
  // Its own work under way: off, in the server's words; Not now stays.
  assert.deepEqual(go({ cur: cur(440, [line(440)]) }), [["Change the ticket", false, "#440 is frozen while it is being built, so its text stays as it is until that ends."], ["Not now", true, null]]);
  const planned = tickets.map((t) => (t.n === 431 ? { ...t, stage: "plan", frozen: true } : t));
  assert.equal(go({ tickets: planned, cur: cur(431, [line(431)]) })[0][2], "#431 is frozen while its blueprint is drawn, so its text stays as it is until that ends.");
  // Frozen through its epic: the part's row carries it.
  const byRow = tickets.map((t) => (t.n === 424 ? { ...t, frozen: true } : t));
  assert.deepEqual(go({ tickets: byRow, cur: cur(424, [line(424)]) })[0], ["Change the ticket", false, "#424 is frozen while its epic is being worked on, so its text stays as it is until that ends."]);
  // The board's epic group alone does not grey it: the server reads only the row.
  const byGroup = { ...releases, slots: releases.slots.map((x) => ({ ...x, units: x.units.map((u) => (u.pin.epic === 421 ? { ...u, frozen: true } : u)) })) };
  assert.deepEqual(go({ releases: byGroup, cur: cur(424, [line(424)]) })[0], ["Change the ticket", true, null]);
  // Another choice of the same name, on a line with no change shown, is left as it came.
  assert.ok(go({ cur: cur(440, [{ ...line(440), edit: undefined }]) })[0][1]);
});

test("chat: a turn a plugin shaped names it on every proposal, and its links are text (D14)", () => {
  const link = "See [the guide](https://x.test/g).";
  const items = [{ id: "c1", label: "Add to the ticket", enabled: true }];
  const lines = [{ seq: 6, at: NOW, who: "helper", text: link, shaped: ["Spec interview"], adds: { n: 431, point: "Keep the last words.", shaped: ["Spec interview"] }, choices: { offer: true, chosen: null, items } },
    { seq: 7, at: NOW, who: "helper", text: link }];
  const cur = { cid: "c1", n: 431, chat: C("c1", "Index ticket titles", "ticket", 431), lines, missing: false, loading: false, found: null };
  const m = chat(state({ cur }), {}, NOW, Z);
  assert.deepEqual(m.lines[0].adds, { n: 431, point: "Keep the last words.", shaped: "Shaped with Spec interview" });
  assert.doesNotMatch(m.lines[0].html, /<a /);
  assert.match(m.lines[0].html, /\[the guide\]\(https:\/\/x\.test\/g\)/);
  assert.match(m.lines[1].html, /<a href="https:\/\/x\.test\/g"/);
  const edit = chat(state({ cur: { ...cur, lines: [{ seq: 8, at: NOW, who: "helper", text: "Change it.", shaped: ["Spec interview"], edit: { n: 431, titleWas: "a", title: "a", was: "x", body: "y", state: "open" } }] } }), {}, NOW, Z);
  assert.equal(edit.lines[0].edit.shaped, "Shaped with Spec interview");
  // The draft card says it in its head, and its text's links are text too.
  const d = { kind: "idea", title: "Print", body: link, epic: null, split: false, subs: [], filed: null, shaped: { skills: ["specs@0123:grill"], labels: ["Spec interview"] } };
  const w = { cid: "c2", n: null, chat: C("c2", "Print", "wizard", null, { draft: "open" }), lines: [{ seq: 4, at: NOW, who: "helper", text: "", shaped: ["Spec interview"], draft: d }], missing: false, loading: false, found: null };
  const card = chat(state({ cur: w }), {}, NOW, Z).lines[0].draft;
  assert.equal(card.shaped, "Shaped with Spec interview");
  assert.doesNotMatch(card.html, /<a /);
  // Its ticket view shows no File press: it is filed from the card, whole.
  const view = ticket(state({ sheet: { kind: "ticket" }, cur: w }), {}, NOW);
  assert.equal(view.file, null);
  assert.equal(view.shaped, "Shaped with Spec interview");
  assert.doesNotMatch(view.html, /<a /);
});

test("chat: the draft card is the latest draft's, while it is open", () => {
  const d = { kind: "idea", title: "Search", body: "What: a box.", epic: null, split: true, subs: [{ title: "a", on: true }, { title: "b", on: true }, { title: "c", on: false }], filed: null };
  const lines = [{ seq: 4, at: NOW, who: "helper", text: "Old", draft: d }, { seq: 5, at: NOW, who: "helper", text: "New", draft: d }];
  const m = chat(state({ cur: { cid: "c2", n: null, chat: C("c2", "Search", "wizard", null, { draft: "open" }), lines, missing: false, loading: false, found: null } }), {}, NOW, Z);
  assert.equal(m.lines[0].draft, undefined);
  assert.equal(m.lines[1].draft.file, "File 3 tickets");
  // Into an epic, only the ticked sub-tickets are filed.
  const into = chat(state({ cur: { cid: "c2", n: null, chat: C("c2", "Search", "wizard", null, { draft: "open" }), lines: [{ ...lines[1], draft: { ...d, epic: 430 } }], missing: false, loading: false, found: null } }), {}, NOW, Z);
  assert.equal(into.lines[0].draft.file, "File 2 tickets");
  // Each sub-ticket's What and Done when is drawn under its title (D11).
  const told = { ...d, subs: [{ title: "a", body: "## What\n\nA box.\n\n## Done when\n\n- It finds.", on: true }, { title: "b", on: true }] };
  const shown = chat(state({ cur: { cid: "c2", n: null, chat: C("c2", "Search", "wizard", null, { draft: "open" }), lines: [{ ...lines[1], draft: told }], missing: false, loading: false, found: null } }), {}, NOW, Z);
  const [a, b] = shown.lines[0].draft.subs;
  assert.match(a.html, /What/); assert.match(a.html, /Done when/); assert.match(a.html, /<li>It finds\.<\/li>/);
  assert.equal(b.html, "");
});

// Rule 4, the charter's O1: a kept draft that does not parse says so in
// plain words where its card stands; the box is empty, nothing of the
// broken row is drawn, and a chat with a draft or none says nothing (OB-73).
test("chat: an unreadable draft is said plainly, with no draft card", () => {
  const d = { kind: "idea", title: "Search", body: "What: a box.", epic: null, split: false, subs: [], filed: null };
  const lines = [{ seq: 4, at: NOW, who: "helper", text: "", draft: d }];
  const m = chat(state({ cur: { cid: "c2", n: null, chat: C("c2", "Search", "wizard", null, { draft: "unreadable" }), lines, missing: false, loading: false, found: null } }), {}, NOW, Z);
  assert.equal(m.draftUnread, "Your saved draft could not be read.");
  assert.equal(m.lines[0].draft, undefined, "no card, no presses, no broken words");
  const open = chat(state({ cur: { cid: "c2", n: null, chat: C("c2", "Search", "wizard", null, { draft: "open" }), lines, missing: false, loading: false, found: null } }), {}, NOW, Z);
  assert.equal(open.draftUnread, undefined, "an open draft says nothing of this");
  const none = chat(state({ cur: { cid: "c2", n: null, chat: C("c2", "Search"), lines, missing: false, loading: false, found: null } }), {}, NOW, Z);
  assert.equal(none.draftUnread, undefined);
});

test("chat: sub-tickets filed into an epic make the chat about the epic", () => {
  const joined = C("c3", "Search", "wizard", null, { draft: "filed", filed: 430, joined: true });
  const m = chat(state({ cur: { cid: "c3", n: null, chat: joined, lines: [], missing: false, loading: false, found: null } }), {}, NOW, Z);
  assert.equal(m.topic.opens, "Open the epic");
  // A filed draft's title leads with the id it was filed as; an epic is moved whole, never prioritized.
  assert.deepEqual([m.topic.n, m.topic.epic, m.topic.prio], [430, false, null]);
  const s = side(state({ chats: [joined] }), {}, NOW);
  assert.equal(s.chats[0].state, "Filed into #430");
  assert.ok(s.chats[0].epic);
  const plain = chat(state({ cur: { cid: "c3", n: null, chat: { ...joined, joined: false }, lines: [], missing: false, loading: false, found: null } }), {}, NOW, Z);
  assert.equal(plain.topic.opens, "Open the ticket");
});

test("board: a factory that plans no releases shows an empty board in industry's words, not DOWN (#13)", () => {
  const none = "This factory plans no releases.";
  const m = board(state({ sheet: { kind: "milestones", plan: null, save: "idle" }, releases: null, releasesError: "", noReleases: none }));
  assert.deepEqual(m, { open: true, loading: false, error: "", none });
  const menu = mega(state({ mega: "milestones", releases: null, noReleases: none }), {}, NOW);
  assert.deepEqual([menu.ready, menu.down, menu.none, menu.cols], [true, false, none, []]);
});

// Hand-made until industry's recorded samples land (OB-66).
test("board: the tickets industry could not read are said by number, in the order sent, each linked with its why", () => {
  const ms = { sheet: { kind: "milestones", plan: null, save: "idle" } };
  const left = [{ issue: 437, why: "more than the read takes" }, { issue: 452, why: "the code host did not answer" }];
  const m = board(state({ ...ms, releases: { ...releases, left_out: left } }));
  assert.deepEqual(m.leftOut, { says: "2 tickets cannot be read now: ", links: [
    { n: 437, href: "/f/acme-web/t/437", why: "more than the read takes" }, { n: 452, href: "/f/acme-web/t/452", why: "the code host did not answer" }] });
  assert.equal(m.leftOut.says + m.leftOut.links.map((x) => "#" + x.n).join(", "), "2 tickets cannot be read now: #437, #452");
  // As sent, never sorted again.
  assert.deepEqual(leftOutOf(state(), [left[1], left[0]]).links.map((x) => x.n), [452, 437]);
  const one = board(state({ ...ms, releases: { ...releases, left_out: [left[0]] } }));
  assert.equal(one.leftOut.says + one.leftOut.links.map((x) => "#" + x.n).join(", "), "1 ticket cannot be read now: #437");
  // None left out: no line, whether the list is absent or empty.
  assert.equal(board(state(ms)).leftOut, null);
  assert.equal(board(state({ ...ms, releases: { ...releases, left_out: [] } })).leftOut, null);
});

test("list: every list of tickets says those industry could not read, a list of chats does not (OB-66)", () => {
  const left = [{ issue: 437, why: "more than the read takes" }];
  const line = { says: "1 ticket cannot be read now: ", links: [{ n: 437, href: "/f/acme-web/t/437", why: "more than the read takes" }] };
  for (const l of [{ kind: "tasks" }, { kind: "stage", stage: "queue" }, { kind: "recent" }, { kind: "needs" }, { kind: "release", release: "all" }, { kind: "search", in: "tickets" }])
    assert.deepEqual(list(state({ leftOut: left, list: l, listHits: { tickets: [], messages: [] } }), {}, NOW).leftOut, line, l.kind);
  assert.equal(list(state({ leftOut: left, list: { kind: "chats" } }), {}, NOW).leftOut, null);
  assert.equal(list(state({ leftOut: left, list: { kind: "search", in: "chats" }, listHits: { tickets: [], messages: [] } }), {}, NOW).leftOut, null);
  assert.equal(list(state({ list: { kind: "tasks" } }), {}, NOW).leftOut, null);
});

/** The state as the server sends it when the releases cannot be read: every ticket in none, and no releases (OB-57). */
const unread = (p = {}) => state({ tickets: state().tickets.map((t) => ({ ...t, release: null })), releases: null, placesUnread: true, ...p });

test("list: tickets whose releases could not be read say so, and no row is in no release (OB-57)", () => {
  const said = "The releases cannot be read now.", ts = state().tickets;
  // "Tickets by release" is not held here: it stays open as OB-109.
  for (const l of [{ kind: "tasks" }, { kind: "recent" }, { kind: "stage", stage: "review" }, { kind: "needs" }]) {
    const m = list(unread({ list: l }), {}, NOW);
    assert.equal(m.places, said, l.kind);
    const rel = m.cols.findIndex((c) => c.key === "rel");
    const rows = m.rows.filter((r) => r.cells[0] !== "");
    assert.ok(rows.length > 0, l.kind);
    assert.ok(rows.every((r) => r.cells[rel] === "Unreadable"), l.kind);
  }
  const all = list(unread({ list: { kind: "tasks" } }), {}, NOW);
  assert.equal(all.rows.length, ts.length);
  assert.equal(list(unread({ list: { kind: "chats" } }), {}, NOW).places, "");
  assert.equal(list(state({ list: { kind: "tasks" } }), {}, NOW).places, "");
});

test("search: a ticket hit whose releases could not be read is unreadable, never in no release (OB-57)", () => {
  const hits = { tickets: [{ kind: "ticket", n: 457, title: "Faster first load", stage: "queue", release: null, related: false }], messages: [] };
  const m = search(unread({ q: "load", hits }), {}, NOW);
  assert.equal(m.tickets[0].where, "Unreadable · waiting its turn");
  const none = search(state({ q: "load", hits }), {}, NOW);
  assert.equal(none.tickets[0].where, "No release · waiting its turn");
});

test("board: a ticket industry could not read is unreadable, never as last read (OB-66)", () => {
  const ms = { sheet: { kind: "milestones", plan: null, save: "idle" } };
  const card = (m, n) => m.cols.flatMap((c) => c.work.flatMap((u) => u.cards)).find((c) => c.n === n);
  // Its row's own read failed: the row is the one the server reads unreadable.
  const row = board(state({ ...ms, tickets: tickets.map((t) => (t.n === 431 ? { ...t, stage: null, kind: "", unread: true } : t)) }));
  assert.deepEqual([card(row, 431).stage, card(row, 431).words, card(row, 431).urgent, card(row, 431).title], ["other", "unreadable", false, "Index ticket titles"]);
  // The board's own ticket says so.
  const rel = { ...releases, slots: releases.slots.map((x) => ({ ...x, units: x.units.map((u) => ({ ...u, tickets: u.tickets.map((t) => (t.issue === 431 ? { ...t, unread: true } : t)) })) })) };
  const b = board(state({ ...ms, releases: rel }));
  assert.deepEqual([card(b, 431).stage, card(b, 431).words, card(b, 431).urgent], ["other", "unreadable", false]);
  assert.equal(stageNameOf({ stage: null, kind: "", unread: true }), "Unreadable");
});

test("chat and ticket view: a row whose pull requests read in part says the rest cannot be read (OB-66)", () => {
  const ts = tickets.map((t) => (t.n === 424 ? { ...t, changesUnread: true } : t));
  const c = C("ch4ng3s2x", "Charts", "ticket", 424);
  const s = state({ tickets: ts, chats: [c], cur: { cid: c.cid, n: 424, chat: c, lines: [], missing: false, loading: false, found: null } });
  assert.equal(progress(s, null).pulls, PULLS_UNREAD);
  assert.ok(!progress(state({ chats: [c], cur: { cid: c.cid, n: 424, chat: c, lines: [], missing: false, loading: false, found: null } }), null).pulls);
});

test("board: epics as one, the finished last, and a plan's moves", () => {
  const m = board(state({ sheet: { kind: "milestones" } }));
  assert.deepEqual(m.cols.map((c) => [c.slot, c.title]), [["current", "0.8 Hiljainen Hirvi"], ["next", "0.9 Ripeä Ilves"], ["backlog", "0.10 Kirkas Kettu"]]);
  assert.ok(m.cols[0].work[0].frozen);
  assert.equal(m.cols[1].work[0].epic, 421);
  assert.deepEqual(m.cols[1].work[0].cards.map((c) => c.n), [424, 425]);
  assert.deepEqual(m.cols[1].done.map((c) => c.n), [409]);
  assert.match(m.lead, /^Current release: 0\.8 Hiljainen Hirvi, which takes patches\. Drag tickets/);
  assert.match(m.lead, /New tickets join the backlog, 0\.10 Kirkas Kettu, at the end\.$/);
  assert.deepEqual(m.releases.map((x) => x.label), ["0.8", "0.9", "0.10"]);
  assert.doesNotMatch(m.autoTitle, /wave/);
  // Auto release deals into next only; the plan leaves current as it was.
  const plan = { moved: 1, urgent: 1, plan: { basis: "b1", board: { current: releases.slots[0].units, next: [...releases.slots[1].units, { pin: { issue: 457 }, tickets: [{ issue: 457, stage: "open", urgent: true }] }], backlog: [] } } };
  const p = board(state({ sheet: { kind: "milestones", plan } }));
  assert.ok(p.preview);
  assert.equal(p.cols[1].work[2].cards[0].from, "0.10");
  assert.equal(p.cols[0].work[0].cards[0].from, null);
  assert.equal(p.plan, "1 urgent ticket goes first; the rest follow in their order, into the next release while it has room for ten. The current release stays as it is, and so does work under way. Nothing is saved until you apply.");
  assert.equal(board(state({ sheet: { kind: "milestones", plan: { ...plan, moved: 0 } } })).plan, "Nothing would move.");
  assert.equal(board(state()).open, false);
  // A pin on an epic is shown on the epic, as on a loose ticket (A14).
  const r = releases, pinned = { ...r, slots: r.slots.map((x, i) => i !== 1 ? x : { ...x, units: x.units.map((u, j) => j ? u : { ...u, pinned: true }) }) };
  const q = board(state({ releases: pinned, sheet: { kind: "milestones" } }));
  assert.equal(q.cols[1].work[0].epic, 421);
  assert.equal(q.cols[1].work[0].pinned, true);
});

test("board: where a held card or epic lands when let go", () => {
  // Let go above itself or just below itself, nothing moves.
  assert.equal(landing({ slot: "next", at: 2 }, "next", 2), null);
  assert.equal(landing({ slot: "next", at: 2 }, "next", 3), null);
  // Down its own column: the gap it leaves closes.
  assert.equal(landing({ slot: "next", at: 0 }, "next", 3), 2);
  assert.equal(landing({ slot: "next", at: 3 }, "next", 1), 1);
  // Into another column, at the end or before a unit.
  assert.equal(landing({ slot: "backlog", at: 4 }, "next", 3), 3);
  assert.equal(landing({ slot: "backlog", at: 0 }, "next", 0), 0);
  // A place it could not find is no move.
  assert.equal(landing({ slot: "backlog", at: 0 }, "next", -1), null);
});

test("board: a drop is read from the board as it is when let go", () => {
  const unit = (key, frozen = false) => ({ key, pin: { issue: +key.slice(1) }, frozen });
  const x = { cols: [{ slot: "current", work: [unit("t1")] }, { slot: "next", work: [unit("t2"), unit("t3"), unit("e4", true)] }, { slot: "backlog", work: [] }] };
  // Found by its key wherever it is now, not where it was when lifted.
  assert.deepEqual(dropOf(x, "t3", { slot: "next", before: 0 }), { pin: { issue: 3 }, to: "next", at: 0 });
  assert.deepEqual(dropOf(x, "t1", { slot: "backlog", before: 0 }), { pin: { issue: 1 }, to: "backlog", at: 0 });
  // Let go where it is: no move.
  assert.equal(dropOf(x, "t3", { slot: "next", before: 2 }), null);
  assert.equal(dropOf(x, "t2", { slot: "next", before: 0 }), null);
  // Frozen work moves too (D5).
  assert.deepEqual(dropOf(x, "e4", { slot: "backlog", before: 0 }), { pin: { issue: 4 }, to: "backlog", at: 0 });
  // Gone: no move.
  assert.equal(dropOf(x, "t9", { slot: "backlog", before: 0 }), null);
  assert.equal(dropOf(x, "t9", { slot: "next", before: 0 }), null);
  assert.equal(dropOf({ ...x, preview: true }, "t3", { slot: "next", before: 0 }), null);
  assert.equal(dropOf({ open: true }, "t3", { slot: "next", before: 0 }), null);
});

test("before the first release: no current release, and nothing moves to it", () => {
  const m = board(state({ releases: first, sheet: { kind: "milestones" } }));
  assert.equal(m.cols[0].title, "No release yet");
  assert.match(m.lead, /^No release yet\. Drag tickets/);
  assert.deepEqual(m.releases.map((x) => x.slot), ["next", "backlog"]);
  const b = topbar(state({ releases: first }));
  assert.equal(b.tag, "–");
  assert.equal(b.label, "Milestones. No release yet");
  assert.match(b.title, /^No release yet\. Working on 0\.9 Ripeä Ilves: /);
  const ms = mega(state({ releases: first, mega: "milestones" }), {}, NOW);
  assert.equal(ms.cols[0].title, "No release yet");
  assert.match(ms.lead, /^No release yet\. Below/);
  const view = { issue: 431, title: "Index ticket titles", text: "", stage: "stop", frozen: false, actions: [], logbook: [] };
  const cur = { cid: "c1", n: 431, chat: C("c1", "Index", "ticket", 431), lines: [], missing: false, loading: false, found: null };
  assert.deepEqual(presses(state({ view, cur })).releases.map((x) => x.label), ["0.8 (current)", "0.9 (next)", "0.10 (backlog)"]);
  assert.deepEqual(presses(state({ releases: first, view, cur })).releases.map((x) => x.slot), ["next", "backlog"]);
});

test("mega, dock and top bar: counts per stage and the current release", () => {
  const t = mega(state({ mega: "tasks" }), {}, NOW);
  assert.equal(t.cols.length, 7);
  // Idea first (D22): a ticket not in line yet.
  assert.deepEqual([t.cols[0].k, t.cols[0].name, t.cols[0].about], ["idea", "Idea", "Not in line yet"]);
  assert.equal(t.cols[4].n, 2);
  assert.equal(t.open, 6);
  const ms = mega(state({ mega: "milestones" }), {}, NOW);
  assert.deepEqual(ms.cols[1].rows.map((r) => r.n), [424, 425, 431]);
  assert.equal(ms.lead, "Current release: 0.8 Hiljainen Hirvi, which takes patches. Below, the releases and the tickets in each.");
  const p = mega(state({ mega: "pins" }), {}, NOW);
  assert.deepEqual(p.cards.map((c) => c.cid), ["dk4m6de2h"]);
  const b = topbar(state());
  assert.equal(b.current, "0.8 Hiljainen Hirvi");
  assert.equal(b.tag, "0.8");
  assert.equal(b.label, "Milestones. Current release: 0.8 Hiljainen Hirvi");
  assert.match(b.title, /^Current release: 0\.8 Hiljainen Hirvi\. Working on 0\.9 Ripeä Ilves: /);
  assert.equal(topbar(state({ releases: null })).label, "Milestones. Releases not read yet");
  assert.equal(b.open, 6);
  assert.equal(b.pins, 1);
  assert.equal(dock(state()).tasks.length, 7);
  assert.equal(dock(state()).releases, null);
});

test("ticket: industry's presses in Obeya's words; frozen keeps its release, not its hold", () => {
  const view = { issue: 431, title: "Index ticket titles", text: "**What**", stage: "stop", frozen: false, actions: [{ kind: "retry", text: "Retry", enabled: true }, { kind: "log", enabled: true }], logbook: [{ id: "c1", at: 1700000000, who: "bea", kind: "", text: "Paused." }] };
  const s = state({ sheet: { kind: "ticket" }, view, cur: { cid: "c1", n: 431, chat: C("c1", "Index", "ticket", 431), lines: [], missing: false, loading: false, found: null } });
  const m = presses(s);
  assert.deepEqual(m.actions.map((a) => a.label), ["Try again"]);
  assert.equal(m.release, "next");
  assert.equal(ticket(s, {}, NOW).comments.length, 1);
  // The ticket view has the same presses as the chat's box.
  const tv = ticket(s, {}, NOW);
  assert.deepEqual(tv.actions.map((a) => [a.kind, a.label, a.primary, a.enabled]), [["retry", "Try again", true, true]]);
  assert.deepEqual([tv.release, tv.inRelease, tv.ships, tv.frozen, tv.pr, tv.tryIt], ["next", true, null, null, null, null]);
  assert.deepEqual(tv.releases.map((r) => r.label), ["0.8 (current)", "0.9 (next)", "0.10 (backlog)"]);
  // Pressed, it shows it is busy.
  assert.equal(ticket({ ...s, busy: { "act:431:retry": true } }, {}, NOW).actions[0].busy, true);
  // Frozen: the band, and its release and moves still the person's (D5); no hold.
  const tf = ticket({ ...s, view: read({ ...view, issue: 440, frozen: true, stage: "build", actions: [{ kind: "hold", enabled: true }, { kind: "top", enabled: true }] }), cur: { ...s.cur, n: 440, chat: C("c1", "Footer", "ticket", 440) } }, {}, NOW);
  assert.deepEqual([tf.frozen, tf.release, tf.actions.map((a) => a.enabled)], ["built", "current", [false, true]]);
  // In an epic: it ships with the epic, and has no release of its own to choose.
  const te = ticket({ ...s, view: read({ ...view, issue: 424, stage: "review", actions: [] }), cur: { ...s.cur, n: 424, chat: C("c1", "Charts", "ticket", 424) } }, {}, NOW);
  assert.deepEqual([te.release, te.ships], ["next", { epic: 421, in: "0.9" }]);
  // An epic's view has no ticket's presses.
  const ep = ticket({ ...s, view: read({ ...view, issue: 421, stage: "queue" }), cur: { ...s.cur, n: 421, chat: C("c1", "Dark mode", "epic", 421) } }, {}, NOW);
  assert.deepEqual([ep.epic, ep.actions, ep.stages], [true, null, null]);
  const fz = presses({ ...s, view: read({ ...view, issue: 440, frozen: true, stage: "build" }), cur: { ...s.cur, n: 440, chat: C("c1", "Footer", "ticket", 440) } });
  assert.equal(fz.frozen, "built");
  assert.equal(fz.release, "current");
  // Frozen because another ticket of its epic is being built: it says so,
  // not that it is being built itself.
  const part = presses({ ...s, view: read({ ...view, issue: 425, frozen: true, stage: "queue" }), cur: { ...s.cur, n: 425, chat: C("c1", "Part", "ticket", 425) } });
  assert.equal(part.frozen, "epic");
  const d = ticket(state({ sheet: { kind: "ticket" }, cur: { cid: "c2", n: null, chat: C("c2", "S", "wizard", null, { draft: "open" }), lines: [{ seq: 1, at: NOW, who: "helper", text: "", draft: { kind: "problem", title: "Broken", body: "It breaks.", epic: 415, split: false, subs: [], filed: null } }], missing: false, loading: false, found: null } }), {}, NOW);
  assert.ok(d.draft);
  assert.equal(d.file, "File the ticket");
  assert.match(d.html, /Part of/);
  // The millwright's options are offered only where this person's comment
  // would be taken as the answer (B10).
  const ask = { question: "Merge or wait?", options: ["Merge", "Wait"], answers: true };
  assert.deepEqual(ticket({ ...s, view: read({ ...view, millwright: { ask, acts: [] } }) }, {}, NOW).ask.options, ["Merge", "Wait"]);
  const reader = ticket({ ...s, view: read({ ...view, millwright: { ask: { ...ask, answers: false }, acts: [] } }) }, {}, NOW);
  assert.equal(reader.ask.question, "Merge or wait?");
  assert.deepEqual(reader.ask.options, []);
});

test("commands: built in, one's own and shared, with where they come from", () => {
  const m = commands(state({ sheet: { kind: "commands" } }));
  assert.deepEqual(m.rows.map((r) => r.src), ["built in", "from @bobby", "yours"]);
  assert.deepEqual(m.rows.map((r) => r.own), [false, false, true]);
});

test("ticket: a part frozen only by its epic keeps industry's presses and its moves, but not hold or release", () => {
  const actions = ["start", "retry", "plan", "refine", "hold", "release", "top"].map((kind) => ({ kind, enabled: true }));
  const view = { issue: 425, title: "Part", text: "", stage: "queue", frozen: true, actions, question: { answers: [{ label: "Yes", choice: "option:1" }], why: null }, logbook: [] };
  const m = presses(state({ view, cur: { cid: "c1", n: 425, chat: C("c1", "Part", "ticket", 425), lines: [], missing: false, loading: false, found: null } }));
  assert.equal(m.frozen, "epic");
  assert.deepEqual(Object.fromEntries(m.actions.map((a) => [a.kind, a.enabled])), { start: true, retry: true, plan: true, refine: true, hold: false, release: false, top: true });
  assert.equal(m.question[0].why, null);
  // Industry's own flag still applies.
  const off = presses(state({ view: { ...view, actions: [{ kind: "start", enabled: false, why: "Not yet" }] }, cur: { cid: "c1", n: 425, chat: C("c1", "Part", "ticket", 425), lines: [], missing: false, loading: false, found: null } }));
  assert.deepEqual(off.actions.map((a) => [a.enabled, a.why]), [[false, "Not yet"]]);
});

test("the factory cannot be read: tickets and releases say so, presses are off, chats stay", () => {
  const view = { issue: 431, title: "Index", text: "", stage: "stop", frozen: false, actions: [{ kind: "retry", enabled: true }], logbook: [] };
  const down = { readable: false };
  const t = ticket(state({ ...down, sheet: { kind: "ticket" }, view, cur: { cid: "c1", n: 431, chat: C("c1", "Index", "ticket", 431), lines: [], missing: false, loading: false, found: null } }), {}, NOW);
  assert.ok(t.down && t.loading);
  assert.equal(presses(state({ ...down, view, cur: { cid: "c1", n: 431, chat: C("c1", "Index", "ticket", 431), lines: [], missing: false, loading: false, found: null } })), null);
  assert.ok(mega(state({ ...down, mega: "tasks" }), {}, NOW).down);
  assert.ok(!mega(state({ ...down, mega: "pins" }), {}, NOW).down);
  assert.equal(board(state({ ...down, sheet: { kind: "milestones" } })).error, "Cannot read the factory now.");
  assert.ok(dock(state(down)).down);
  assert.ok(side(state(down), {}, NOW).down);
  assert.ok(list(state({ ...down, list: { kind: "tasks" } }), {}, NOW).down);
  assert.ok(!list(state({ ...down, list: { kind: "chats" } }), {}, NOW).down);
  const offer = { offer: true, chosen: null, items: [{ id: "c1", label: "Hold #431", enabled: true, why: null }] };
  const again = { offer: true, chosen: null, items: [{ id: "c1", label: "Try again", enabled: true, why: null }] };
  const reply = { offer: false, chosen: null, items: [{ id: "c1", label: "Yes", enabled: true, why: null }] };
  const lines = [{ seq: 1, at: NOW, who: "helper", text: "Hold it?", choices: offer }, { seq: 2, at: NOW, who: "helper", text: "Could not answer.", choices: again, failed: true },
    { seq: 3, at: NOW, who: "helper", text: "Shall I?", choices: reply }];
  const cur = { cid: "sb9x4tk3q", n: null, chat: state().chats[0], lines, missing: false, loading: false, found: null };
  const m = chat(state({ ...down, cur }), {}, NOW, Z);
  assert.deepEqual(m.lines.map((l) => [l.choices.items[0].enabled, !!l.failed]), [[false, false], [true, true], [true, false]]);
  assert.equal(m.lines[0].choices.items[0].why, "Cannot read the factory now.");
  const up = chat(state({ cur }), {}, NOW, Z);
  assert.deepEqual(up.lines.map((l) => l.choices.items[0].enabled), [true, true, true]);
});

test("chat and ticket: a ticket ready to merge offers where to try it, only at a web address (A22)", () => {
  const ready = (n, text, t) => ({ seq: n, at: NOW, who: "status", text, status: { n: 424, from: "build", to: "review", by: "factory", try: t } });
  const lines = [ready(1, "#424 is ready to merge. Try it: uat-454.acme.tehas", { url: "https://uat-454.acme.tehas/", host: "uat-454.acme.tehas" }),
    ready(2, "#424 is ready to merge.", undefined),
    ready(3, "#424 is ready to merge. Try it: x.test", { url: "javascript:alert(1)", host: "x.test" }),
    ready(4, "#424 is ready to merge. Try it: other.test", { url: "https://uat-454.acme.tehas/", host: "uat-454.acme.tehas" })];
  const m = chat(state({ cur: { cid: "c1", n: 424, chat: C("c1", "Charts read in dark", "ticket", 424), lines, missing: false, loading: false, found: null } }), {}, NOW, Z);
  assert.deepEqual(m.lines[0].try, { url: "https://uat-454.acme.tehas/", host: "uat-454.acme.tehas" });
  assert.doesNotMatch(m.lines[0].html, /Try it/);
  assert.match(m.lines[0].html, /is ready to merge\.<\/p>$/);
  // No preview, an address that is not a web address, or words that do not
  // end with its host: no link, the words as they are.
  for (const k of [1, 2, 3]) assert.equal(m.lines[k].try, undefined);
  assert.match(m.lines[2].html, /Try it: x\.test/);
  const view = { issue: 424, title: "Charts read in dark", text: "", stage: "review", frozen: false, actions: [], logbook: [], tryIt: { url: "http://uat-454.acme.tehas:8080/", host: "uat-454.acme.tehas:8080" } };
  const s = state({ sheet: { kind: "ticket" }, view, cur: { cid: "c1", n: 424, chat: C("c1", "Charts", "ticket", 424), lines: [], missing: false, loading: false, found: null } });
  assert.deepEqual(presses(s).tryIt, view.tryIt);
  // The ticket view offers the same preview, and the pull request from its progress.
  const link = { kind: "link", href: "https://t.test/pull/454", text: "Pull request #454" };
  const tr = ticket({ ...s, view: read({ ...view, progress: { detail: { tone: "review", rows: [[link]] } } }) }, {}, NOW);
  assert.deepEqual([tr.tryIt, tr.pr], [view.tryIt, "https://t.test/pull/454"]);
  // The preview is offered at any stage while it serves (D40), but not on a finished ticket.
  assert.deepEqual(ticket({ ...s, view: read({ ...view, stage: "stop" }) }, {}, NOW).tryIt, view.tryIt);
  assert.deepEqual(presses({ ...s, view: read({ ...view, stage: "build" }) }).tryIt, view.tryIt);
  assert.equal(ticket({ ...s, view: read({ ...view, stage: "ship" }) }, {}, NOW).tryIt, null);
  assert.equal(presses({ ...s, view: read({ ...view, stage: "ship" }) }).tryIt, null);
  assert.equal(presses({ ...s, view: read({ ...view, tryIt: { url: "data:text/html,x", host: "x" } }) }).tryIt, null);
  assert.equal(presses({ ...s, view: read({ ...view, tryIt: null }) }).tryIt, null);
});

test("chat and ticket: pull requests industry could not read are said to be unreadable, never none", () => {
  const view = { issue: 424, title: "Charts read in dark", text: "", stage: "review", frozen: false, actions: [], logbook: [] };
  const s = state({ sheet: { kind: "ticket" }, cur: { cid: "c1", n: 424, chat: C("c1", "Charts", "ticket", 424), lines: [], missing: false, loading: false, found: null } });
  const said = (v) => [progress(s, read(v))?.pulls || null, /** @type {any} */ (ticket({ ...s, view: read(v) }, {}, NOW)).pulls];
  assert.deepEqual(said({ ...view, changes_unread: true }), [PULLS_UNREAD, PULLS_UNREAD]);
  assert.equal(PULLS_UNREAD, "The pull requests cannot be read now.");
  for (const v of [view, { ...view, changes_unread: false }]) assert.deepEqual(said(v), [null, null]);
  // A pull request sent with the flag is never shown: not as a press in the
  // chat or the ticket view, nor in the view's details (hard rule 4).
  const link = { kind: "link", href: "https://t.test/pull/454", text: "Pull request #454" };
  const both = { ...view, progress: { detail: { tone: "review", rows: [[{ kind: "what", text: "Waiting" }], [link]] } } };
  const shown = (v) => { const t = /** @type {any} */ (ticket({ ...s, view: read(v) }, {}, NOW)); return [presses({ ...s, view: read(v) }).pr, t.pr, t.detail.rows.flat().some((x) => x.kind === "link")]; };
  assert.deepEqual(shown(both), ["https://t.test/pull/454", "https://t.test/pull/454", true]);
  assert.deepEqual(shown({ ...both, changes_unread: true }), [null, null, false]);
  assert.deepEqual(/** @type {any} */ (ticket({ ...s, view: read({ ...both, changes_unread: true }) }, {}, NOW)).detail.rows, [[{ kind: "what", text: "Waiting" }]]);
});

test("ticket: the list's place to try it stands in until the view is read again (A22)", () => {
  const at = { url: "https://uat-454.acme.tehas/", host: "uat-454.acme.tehas" };
  const view = { issue: 424, title: "Charts read in dark", text: "", stage: "review", frozen: false, actions: [], logbook: [], tryIt: null };
  const s = state({ tickets: tickets.map((t) => (t.n === 424 ? { ...t, tryIt: at } : t)), sheet: { kind: "ticket" }, view, cur: { cid: "c1", n: 424, chat: C("c1", "Charts", "ticket", 424), lines: [], missing: false, loading: false, found: null } });
  assert.deepEqual(presses(s).tryIt, at);
});

test("presses under the box: an epic's own, none for a new ticket's chat", () => {
  const epic = (more = {}) => state({ cur: { cid: "dk4m6de2h", n: 421, chat: C("dk4m6de2h", "Dark mode", "epic", 421), lines: [], missing: false, loading: false, found: null }, ...more });
  const e = presses(epic());
  assert.deepEqual({ epic: e.epic, release: e.release, front: e.front, frozen: e.frozen }, { epic: true, release: "next", front: null, frozen: false });
  assert.equal(e.actions, undefined);
  // Behind another unit of its release, it can move to the front.
  const later = { ...releases, slots: releases.slots.map((x) => (x.slot === "next" ? { ...x, units: [x.units[1], x.units[0], x.units[2]] } : x)) };
  assert.equal(presses(epic({ releases: later })).front, 0);
  // Being worked on, it moves too (D5): to the very front, before work under way.
  const busy = { ...releases, slots: releases.slots.map((x) => (x.slot === "next" ? { ...x, units: [x.units[1], { ...x.units[0], frozen: true }, x.units[2]] } : x)) };
  assert.deepEqual([presses(epic({ releases: busy })).release, presses(epic({ releases: busy })).front, presses(epic({ releases: busy })).frozen], ["next", 0, true]);
  assert.equal(presses(state({ cur: { cid: "c2", n: null, chat: C("c2", "New", "wizard", null), lines: [], missing: false, loading: false, found: null } })), null);
});

test("an epic never goes into the current release; a ticket on its own does (D8)", () => {
  const epic = (more = {}) => state({ cur: { cid: "dk4m6de2h", n: 421, chat: C("dk4m6de2h", "Dark mode", "epic", 421), lines: [], missing: false, loading: false, found: null }, ...more });
  assert.deepEqual(presses(epic()).releases.map((/** @type {any} */ r) => r.slot), ["next", "backlog"]);
  // One already in current keeps it, to move within it or out.
  const there = { ...releases, slots: releases.slots.map((x) => (x.slot === "current" ? { ...x, units: [...x.units, releases.slots[1].units[0]] } : x.slot === "next" ? { ...x, units: x.units.slice(1) } : x)) };
  assert.deepEqual(presses(epic({ releases: there })).releases.map((/** @type {any} */ r) => r.slot), ["current", "next", "backlog"]);
  const b = board(state({ sheet: { kind: "milestones", plan: null } }));
  assert.deepEqual(b.cols.map((/** @type {any} */ c) => c.epicReleases.map((/** @type {any} */ r) => r.slot).join(" ")), ["current next backlog", "next backlog", "next backlog"]);
  assert.deepEqual(b.releases.map((/** @type {any} */ r) => r.slot), ["current", "next", "backlog"]);
  assert.equal(b.patchesOnly, "The current release takes bugs and chores only.");
  // Held over current, an epic has no drop; a ticket on its own has.
  assert.equal(refuses(b, "e421", "current"), true);
  assert.equal(dropOf(b, "e421", { slot: "current", before: 0 }), null);
  assert.equal(refuses(b, "e421", "backlog"), false);
  assert.deepEqual(dropOf(b, "t457", { slot: "current", before: 0 }), { pin: { issue: 457 }, to: "current", at: 0 });
  const inCur = board(state({ releases: there, sheet: { kind: "milestones", plan: null } }));
  assert.equal(refuses(inCur, "e421", "current"), false);
});

test("an epic's Ask for a blueprint: its tickets not started, and why the others are left out (D9)", () => {
  const of = (/** @type {any[]} */ ts) => (/** @type {number} */ k) => ts.find((t) => t.n === k) || null;
  const parts = [T(1, "a", "queue"), T(2, "b", "queue", { hold: { reason: "x" } }), T(3, "c", "queue", { frozen: true }), T(4, "d", "build"), T(5, "e", "ship"), T(6, "f", "ship"), T(7, "g", "queue")];
  const p = planOf({ n: 9, parts: [7, 1, 2, 3, 4, 5, 6, 8] }, of(parts));
  assert.deepEqual(p.parts, [7, 1, 3], "in the epic's order; one frozen only by its epic's work is asked too");
  assert.equal(p.left, "1 is already further along, 2 are finished, 1 is on hold and 1 is not readable now");
  // A part the list does not hold is left out and said so, never guessed.
  assert.equal(planOf({ n: 9, parts: [1, 8, 7] }, of(parts)).left, "1 is not readable now");
  assert.equal(planOf({ n: 9, parts: [8] }, of(parts)).why, "No ticket of epic #9 waits for a blueprint: 1 is not readable now.");
  // A part industry could not read (OB-66) is not readable now, never further along.
  assert.equal(planOf({ n: 9, parts: [1, 10] }, of(parts.concat([T(10, "j", null, { kind: "", unread: true })]))).left, "1 is not readable now");
  assert.equal(p.why, null);
  assert.equal(planSaid(9, 2, p.left, []), "Asked for a blueprint for 2 tickets of epic #9. " + p.left + ".");
  assert.equal(planSaid(9, 1, "", [{ n: 7, why: "It is held. Release it first." }]), "Asked for a blueprint for 1 ticket of epic #9. #7 was refused: It is held. Release it first.");
  assert.equal(planSaid(9, 0, "", [{ n: 7, why: "No." }]), "No blueprint was asked for on epic #9. #7 was refused: No.");
  assert.equal(planOf({ n: 9, parts: [4, 5] }, of(parts)).why, "No ticket of epic #9 waits for a blueprint: 1 is already further along and 1 is finished.");
  assert.equal(planOf({ n: 9, parts: [] }, of(parts)).why, "Epic #9 has no tickets yet.");
  // Under the box: off with its reason when nothing qualifies, busy while it asks.
  const epic = (more = {}) => state({ cur: { cid: "dk4m6de2h", n: 421, chat: C("dk4m6de2h", "Dark mode", "epic", 421), lines: [], missing: false, loading: false, found: null }, ...more });
  assert.deepEqual(presses(epic()).plan, { parts: [], left: "2 are already further along", why: "No ticket of epic #421 waits for a blueprint: 2 are already further along.", busy: false });
  const queued = tickets.map((t) => (t.n === 424 ? { ...t, stage: "queue", frozen: false } : t));
  assert.deepEqual([presses(epic({ tickets: queued, busy: { "epicplan:421": true } })).plan.parts, presses(epic({ tickets: queued, busy: { "epicplan:421": true } })).plan.busy], [[424], true]);
});

test("chat: the head's title leads with the ticket's id, and its corner has Prioritize and the logbook's press", () => {
  const tc = C("t4", "Index ticket titles", "ticket", 431);
  const open = (c, p = {}) => chat(state({ cur: { cid: c.cid, n: c.ticket, chat: c, lines: [], missing: false, loading: false, found: null }, ...p }), {}, NOW, Z).topic;
  const t = open(tc);
  assert.deepEqual([t.n, t.epic, t.opens, t.prio, t.logShow], [431, false, "Open the ticket", 431, false]);
  // Put away, the logbook comes back by a press in the corner.
  assert.equal(open(tc, { logHidden: true }).logShow, true);
  // Not in a release: nothing to prioritize.
  assert.equal(open(C("t5", "Labels", "ticket", 409), { tickets: tickets.map((x) => (x.n === 409 ? { ...x, release: null } : x)) }).prio, null);
  const e = open(C("dk4m6de2h", "Dark mode for the dashboard", "epic", 421));
  assert.deepEqual([e.n, e.epic, e.opens, e.prio], [421, true, "Open the epic", null]);
  // A draft not filed yet has no id and no logbook.
  const d = open(C("w1", "Search", "wizard", null, { draft: "open" }), { logHidden: true });
  assert.deepEqual([d.n, d.opens, d.logShow], [null, "Open the draft", false]);
});

test("logbook: the filed ticket's issue, who opened it, its text and its comments", () => {
  const tc = C("t4", "Index ticket titles", "ticket", 431);
  const at = (c, p = {}) => state({ cur: { cid: c ? c.cid : null, n: c ? c.ticket : null, chat: c, lines: [], missing: false, loading: false, found: null }, ...p });
  assert.equal(logOf(at(tc)), 431);
  assert.equal(logOf(at(C("w1", "Search", "wizard", null, { filed: 460 }))), 460);
  assert.equal(logOf(at(C("w2", "Search"))), null);
  assert.deepEqual(logbook(at(tc, { logHidden: true }), {}, NOW), { open: false });
  assert.deepEqual(logbook(at(tc), {}, NOW), { open: true, n: 431, url: "https://t.test/431", loading: true, down: false });
  const view = { issue: 431, title: "Index", url: "https://t.test/issues/431", text: "**What**", stage: "stop", logbook: [
    { id: "opened", at: (NOW - 5 * H) / 1000, who: "bea", kind: "opened", text: "x" }, { id: "c1", at: (NOW - 2 * H) / 1000, who: "tehas[bot]", kind: "", text: "Paused." }] };
  const m = logbook(at(tc, { view }), {}, NOW);
  assert.deepEqual([m.url, m.pill, m.by, m.at, m.html], ["https://t.test/issues/431", "ask", "bea", "5 h ago", "<p><strong>What</strong></p>"]);
  assert.deepEqual(m.comments, [{ who: "tehas[bot]", bot: true, at: "2 h ago", html: "<p>Paused.</p>" }]);
  // The issue's labels, as the tracker has them; none, or anything else, is none.
  assert.deepEqual(m.labels, []);
  const labelled = (labels) => logbook(at(tc, { view, tickets: tickets.map((x) => (x.n === 431 ? { ...x, labels } : x)) }), {}, NOW).labels;
  assert.deepEqual(labelled(["bug", "search"]), ["bug", "search"]);
  assert.deepEqual(labelled(["bug", "", 7, null]), ["bug"]);
  assert.deepEqual(labelled("bug"), []);
  // With no opened entry, the ticket's author opened it.
  assert.equal(logbook(at(tc, { view: { ...view, logbook: [] } }), {}, NOW).by, "bea");
});

test("logbook: an answer by a plugin (D34) is the factory's bot's comment, drawn by its text", () => {
  const tc = C("t4", "Decide what a limit counts", "ticket", 418);
  const BOT = "tehas-acme[bot]", plugin = { name: "audit", commit: "0123456" };
  const view = { issue: 418, title: "Decide", url: "https://t.test/issues/418", text: "", stage: "stop", logbook: [
    { id: "opened", at: (NOW - 5 * H) / 1000, who: "bea", kind: "opened", text: "x" },
    { id: "a", at: (NOW - 2 * H) / 1000, who: BOT, kind: "answer", how: "plugin", by: BOT, plugin, text: "Per **account**." },
    { id: "b", at: (NOW - H) / 1000, who: BOT, kind: "widget", text: "The audit's summary.", blocks: [{ type: "table", rows: [["a"]] }] }] };
  const s = state({ cur: { cid: tc.cid, n: 418, chat: tc, lines: [], missing: false, loading: false, found: null }, view });
  const m = logbook(s, {}, NOW);
  assert.deepEqual(m.comments, [{ who: BOT, bot: true, at: "2 h ago", html: "<p>Per <strong>account</strong>.</p>" },
    { who: BOT, bot: true, at: "1 h ago", html: "<p>The audit's summary.</p>" }]);
  assert.ok(m.comments.every((c) => c.who !== s.login), "never the person's own");
});

test("closing (D15): offered only as industry lists it, last, and the logbook says how", () => {
  const ALL = ["completed", "not_planned", "duplicate"];
  assert.deepEqual(closeReasons({ kind: "close", reasons: ALL }), ALL);
  for (const bad of [{}, { reasons: [] }, { reasons: "completed" }, { reasons: ["completed", "wontfix"] }, { reasons: ["completed", "completed"] }, null]) assert.equal(closeReasons(bad), null, JSON.stringify(bad));
  assert.deepEqual(rest([{ kind: "close" }, { kind: "retry" }, { kind: "answer" }, { kind: "start" }]).map((a) => a.kind), ["start", "retry", "answer", "close"]);
  const tc = C("t4", "Index ticket titles", "ticket", 431);
  const at = (p = {}) => state({ cur: { cid: tc.cid, n: 431, chat: tc, lines: [], missing: false, loading: false, found: null }, ...p });
  const act = (more) => ({ issue: 431, stage: "stop", actions: [{ kind: "retry", enabled: true, why: null }, { kind: "close", enabled: false, why: "Not now.", ...more }] });
  const ps = /** @type {any} */ (presses(at({ view: act({ reasons: ALL }) })));
  assert.deepEqual(ps.actions.map((a) => [a.kind, a.label, a.enabled, a.why]), [["retry", "Try again", true, null], ["close", "Close ticket", false, "Not now."]]);
  assert.deepEqual(ps.actions[1].reasons, ALL);
  // A close whose ways do not read is not offered: never guessed.
  assert.deepEqual(/** @type {any} */ (presses(at({ view: act({ reasons: ["sometime"] }) }))).actions.map((a) => a.kind), ["retry"]);
  // An epic's chat offers Close epic once its view is read.
  const ec = C("dk4m6de2h", "Dark mode for the dashboard", "epic", 421);
  const ep = (view) => /** @type {any} */ (presses(state({ cur: { cid: ec.cid, n: 421, chat: ec, lines: [], missing: false, loading: false, found: null }, view })));
  assert.equal(ep(null).close, null);
  assert.deepEqual([ep({ issue: 421, actions: [{ kind: "close", enabled: true, why: null, reasons: ALL }] }).close.label], ["Close epic"]);
  // The logbook: the pill names how it was closed, the note is a comment, and the closing links to the ticket it duplicates.
  const shut = (logbook, state = { kind: "done" }) => ({ issue: 431, state, logbook });
  assert.equal(closedOf(read(shut([{ kind: "" }]))), null);
  assert.equal(closedOf(null), null);
  assert.deepEqual(closedOf(read(shut([{ kind: "closed", reason: "not_planned" }]))), { says: "Closed (not planned)", as: "not planned" });
  assert.deepEqual(closedOf(read(shut([{ kind: "closed", reason: "someday" }]))), { says: "Closed", as: "" });
  // Only while the view says it is closed, and never once it was reopened:
  // a ticket back in the line is not shown closed on its old closing.
  assert.equal(closedOf(read(shut([{ kind: "closed", reason: "completed" }], { kind: "queue" }))), null);
  assert.equal(closedOf(read(shut([{ kind: "closed", reason: "completed" }, { kind: "reopened" }]))), null);
  assert.deepEqual(closedOf(read(shut([{ kind: "closed", reason: "completed" }, { kind: "reopened" }, { kind: "closed", reason: "duplicate" }]))).as, "a duplicate");
  // A closed ticket's stages: none current, none ticked, Shipped least of all, and no facts.
  assert.deepEqual(closedStages([{ key: "idea", name: "Idea", mark: "done", small: "" }, { key: "line", name: "In line", mark: "done", small: "" }, { key: "prod", name: "Production, paused", mark: "stop", small: "3 turns" }, { key: "ship", name: "Shipped", mark: "done", small: "today" }]),
    [{ key: "idea", name: "Idea", mark: "todo", small: "" }, { key: "line", name: "In line", mark: "todo", small: "" }, { key: "prod", name: "Production", mark: "todo", small: "" }, { key: "ship", name: "Shipped", mark: "todo", small: "" }]);
  const view = { issue: 431, title: "Index", stage: "ship", text: "", logbook: [
    { id: "opened", at: (NOW - 5 * H) / 1000, who: "bea", kind: "opened", text: "x" }, { id: "c1", at: (NOW - H) / 1000, who: "alice", kind: "", text: "Same as the other.\n\nDuplicate of #457." },
    { id: "closed", at: (NOW - H) / 1000, who: "alice", kind: "closed", reason: "duplicate", of: 457, text: "" }] };
  const m = logbook(at({ view }), {}, NOW);
  assert.deepEqual([m.pill, m.says], ["done", "Closed (duplicate)"]);
  assert.equal(m.comments.length, 2);
  assert.match(m.comments[0].html, /Duplicate of <a class="obeya-ref-chip obeya-ticket" href="\/f\/acme-web\/t\/457"/);
  assert.deepEqual(m.comments[1], { closed: true, who: "alice", bot: false, at: "1 h ago", as: "a duplicate", dup: { n: 457, href: "/f/acme-web/t/457" } });
  // A duplicate's target that does not read links nowhere.
  assert.equal(logbook(at({ view: { ...view, logbook: [{ ...view.logbook[2], of: "457" }] } }), {}, NOW).comments[0].dup, null);
  // The ticket view: the same pill, and the closing is not a comment.
  const tv = /** @type {any} */ (ticket(at({ view, sheet: { kind: "ticket" } }), {}, NOW));
  assert.deepEqual([tv.pill, tv.says, tv.comments.length], ["done", "Closed (duplicate)", 1]);
  // Its stages have no current one and no Shipped tick, and no detail; nor does the chat's progress.
  const prog = { stages: [{ key: "idea", name: "Idea", mark: "done", fact: { text: "" } }, { key: "line", name: "In line", mark: "now", fact: { text: "9th in line" } }, { key: "ship", name: "Shipped", mark: "todo" }], detail: { at: 1, tone: "line", rows: [] } };
  const tc2 = /** @type {any} */ (ticket(at({ view: { ...view, progress: prog }, sheet: { kind: "ticket" } }), {}, NOW));
  assert.deepEqual(tc2.stages.map((x) => [x.mark, x.small]), [["todo", ""], ["todo", ""], ["todo", ""]]);
  assert.equal(tc2.detail, null);
  const cp = /** @type {any} */ (progress(at({ tickets: [] }), read({ ...view, progress: prog })));
  assert.deepEqual([cp.n, cp.stages.map((x) => x.mark).join()], [431, "todo,todo,todo"]);
});

test("columns: a width within its bounds and the room left, and a box folded onto a press", () => {
  assert.equal(width(1000, 220, 480, 2000), 480);
  assert.equal(width(100, 220, 480, 2000), 220);
  assert.equal(width(400, 220, 480, 300), 300);
  assert.equal(width(300.4, 220, 480, 2000), 300);
  const [a, b] = fold({ left: 100, top: 50, width: 400, height: 600 }, { left: 900, top: 20, width: 40, height: 40 });
  assert.equal(a.transform, "translate(0, 0) scale(1, 1)");
  assert.equal(b.transform, "translate(800px, -30px) scale(0.1, 0.06666666666666667)");
  assert.equal(b.borderRadius, "200px");
});

test("the release presses: always there, off unless they can be made, Approve once prepared (D10)", () => {
  const offer = (more = {}) => ({ version: "0.9.0", state: "none", prepare: { can: false, why: "4 tickets in 0.9 are still open." }, release: { can: false, why: "Prepare the release first." }, pull: null, changes: [], notes: null, uat: null, ...more });
  const prepared = offer({ version: "0.8.1", state: "prepared", prepare: { can: false, why: "A version bump waits to be released." }, release: { can: true, why: null },
    pull: { number: 480, url: "https://t.test/pull/480" }, notes: "Fixes since **0.8.0**.", uat: { url: "https://uat.test/", state: "serving" },
    changes: [{ issue: 423, title: "Mode", kind: "bug" }, { issue: 422, title: "Tokens", kind: "feature" }, { issue: 416, title: "Count", kind: "chore" }, { issue: 409, title: "Labels", kind: "feature" }, { issue: 410, title: "Scope", kind: "docs" }] });
  // Off with industry's why; a minor is named by its minor.
  const minor = pressOf({ minor: offer(), patch: offer({ version: "0.8.1", prepare: { can: true, why: null } }) }, "minor");
  assert.deepEqual([minor.label, minor.on, minor.why, minor.approve], ["Prepare release 0.9", false, "4 tickets in 0.9 are still open.", null]);
  const patch = pressOf({ minor: offer(), patch: offer({ version: "0.8.1", prepare: { can: true, why: null } }) }, "patch");
  assert.deepEqual([patch.label, patch.on, patch.why, patch.name, patch.version], ["Prepare patch 0.8.1", true, null, "patch 0.8.1", "0.8.1"]);
  assert.equal(pressOf({ minor: offer(), patch: offer({ prepare: { can: true, why: null } }) }, "patch", true).on, false, "busy, it is off");
  // Left out, or one that does not read: off and unreadable, never on (D24).
  for (const k of /** @type {const} */ (["minor", "patch"])) {
    for (const bad of [undefined, null, "yes", { [k]: { ...offer(), prepare: { can: "yes" } } }, { [k]: offer({ state: "pending" }) }, { [k]: offer({ state: "prepared", release: { can: true, why: null } }) },
      { [k]: offer({ prepare: { can: false, why: null } }) }, { [k]: { ...offer(), uat: undefined } }]) {
      assert.deepEqual([pressOf(bad, k).on, pressOf(bad, k).why], [false, PRESSES_UNREAD], JSON.stringify(bad));
    }
  }
  assert.equal(soundOffer(prepared), true);
  // Prepared: Approve, on, with the changelog grouped and the UAT link.
  const p = pressOf({ minor: offer(), patch: prepared }, "patch");
  assert.deepEqual([p.label, p.on, p.why], ["Approve patch 0.8.1", true, null]);
  assert.deepEqual(p.approve.groups, [{ label: "Features", lines: [{ n: 422, title: "Tokens" }, { n: 409, title: "Labels" }] }, { label: "Bugs", lines: [{ n: 423, title: "Mode" }] },
    { label: "Chores", lines: [{ n: 416, title: "Count" }] }, { label: "Other", lines: [{ n: 410, title: "Scope" }] }]);
  assert.deepEqual([p.approve.title, p.approve.version, p.approve.pull, p.approve.uat, p.approve.uatSays, p.approve.can, p.approve.notes, p.approve.rolls],
    ["Approve patch 0.8.1", "0.8.1", { number: 480, url: "https://t.test/pull/480" }, "https://uat.test/", null, true, "Fixes since **0.8.0**.", false]);
  // A preview not serving says so in plain words; one with no web address is not served.
  assert.equal(approveOf({ ...prepared, uat: { url: null, state: "building" } }, "minor", "release 0.9").uatSays, "The UAT preview is not up yet: it is being built.");
  assert.equal(approveOf({ ...prepared, uat: { url: "javascript:alert(1)", state: "serving" } }, "minor", "release 0.9").uat, null);
  assert.equal(approveOf({ ...prepared, uat: null }, "minor", "release 0.9").uatSays, "The UAT preview is not up yet.");
  assert.equal(approveOf({ ...prepared, uat: { url: null, state: "cold_start" } }, "minor", "release 0.9").uatSays, "The UAT preview is not up yet: its state is cold start.");
  const no = approveOf({ ...prepared, release: { can: false, why: "The checks of the version bump have not passed yet." } }, "minor", "release 0.9");
  assert.deepEqual([no.can, no.why, no.rolls], [false, "The checks of the version bump have not passed yet.", true]);
  // On the board: next's head has the minor, current's the patch.
  const b = board(state({ releases: { ...releases, release: { minor: offer(), patch: prepared } }, sheet: { kind: "milestones", plan: null } }));
  assert.deepEqual([b.presses.next.label, b.presses.current.label], ["Prepare release 0.9", "Approve patch 0.8.1"]);
  const left = board(state({ sheet: { kind: "milestones", plan: null } }));
  assert.deepEqual([left.presses.next.on, left.presses.next.why, left.presses.current.on, left.presses.current.why], [false, PRESSES_UNREAD, false, PRESSES_UNREAD]);
});

test("the release roll: one quiet line under a press of a factory that rolls, nothing when it does not read (D13)", () => {
  // The page's clock and the stamps as the page parsed them (Local's
  // stamp): fixed numbers, 2026-11-18 12:00 and 11:48 UTC.
  const now = 1795003200000, at = "2026-11-18T11:48:00Z";
  const z = { ...Z, stamp: (/** @type {string | null} */ s) => (s === at ? 1795002480000 : null) };
  const roll = (state, why = null, at = null, mode = "prepare", auto = false) => ({ mode, state, at, why, auto });
  const offer = (more = {}) => ({ version: "0.9.0", state: "none", prepare: { can: true, why: null }, release: { can: false, why: "Prepare the release first." }, pull: null, changes: [], notes: null, uat: null, ...more });
  const prepared = offer({ state: "prepared", prepare: { can: false, why: "A version bump waits to be released." }, release: { can: true, why: null }, pull: { number: 480, url: "https://t.test/pull/480" } });
  const says = (o, kind = "minor") => pressOf({ minor: o, patch: o }, kind, false, now, z).roll;
  // Waiting: why, in industry's words; a why the press already says is not said twice.
  assert.equal(says(offer({ roll: roll("waiting", "#51 in 0.9 is held.") })), "Rolls on its own once it is done: #51 in 0.9 is held.");
  const off = offer({ prepare: { can: false, why: "2 tickets in 0.9 are still open." }, roll: roll("waiting", "2 tickets in 0.9 are still open.") });
  assert.deepEqual([pressOf({ minor: off, patch: off }, "minor", false, now).why, says(off)], ["2 tickets in 0.9 are still open.", "Rolls on its own once it is done."]);
  assert.equal(says(offer({ roll: roll("due") })), "Done. The version bump is prepared on the next pass.");
  // Prepared on its own: the line, and the Approve dialog says it once.
  const auto = { ...prepared, roll: roll("prepared", null, at, "prepare", true) };
  assert.equal(says(auto), "Prepared on its own 12 min ago. Approve it to release.");
  assert.equal(pressOf({ minor: auto, patch: auto }, "patch", false, now, z).approve.auto, "The version bump was prepared on its own 12 min ago, once the release was done.");
  // A stamp missing, or one the page could not parse: the line names no
  // time, never a made-up one. The same without the page's Local at all.
  for (const t of [null, "soon"]) {
    const o = { ...prepared, roll: roll("prepared", null, t, "prepare", true) };
    assert.equal(says(o), "Prepared on its own. Approve it to release.", String(t));
    assert.equal(pressOf({ minor: o, patch: o }, "patch", false, now, z).approve.auto, "The version bump was prepared on its own, once the release was done.", String(t));
  }
  assert.equal(pressOf({ minor: auto, patch: auto }, "patch", false, now).roll, "Prepared on its own. Approve it to release.");
  // A bump a person prepared, while the factory rolls, is not "on its own".
  const own = { ...prepared, roll: roll("prepared", null, at) };
  assert.equal(says(own), null);
  assert.equal(pressOf({ minor: own, patch: own }, "patch", false, now).approve.auto, null);
  // Industry 2.0 says on every roll whether it prepared the bump: a roll
  // without it, or with anything but a boolean, does not read, and is
  // never taken as "on its own".
  const bare = { mode: "prepare", state: "prepared", at, why: null };
  for (const r of [bare, { ...auto.roll, auto: "true" }, { ...auto.roll, auto: 1 }, { ...auto.roll, auto: null }]) {
    assert.equal(soundRoll(r), false, JSON.stringify(r));
    assert.equal(says({ ...prepared, roll: r }), null, JSON.stringify(r));
    assert.equal(pressOf({ minor: { ...prepared, roll: r }, patch: { ...prepared, roll: r } }, "patch", false, now).approve.auto, null, JSON.stringify(r));
  }
  assert.equal(soundRoll({ ...roll("due"), auto: undefined }), false);
  assert.equal(pressOf({ minor: prepared, patch: prepared }, "patch", false, now).approve.auto, null, "a person's bump says nothing of it");
  // A factory that does not roll, a roll left out because it did not read, and a roll that does not read: nothing.
  for (const o of [offer({ roll: roll("off", "A person prepares each release: rolling forward is off.", null, "off") }), offer(), offer({ roll: "prepare" }),
    offer({ roll: roll("due", null, null, "release") }), offer({ roll: roll("ready") }), offer({ roll: roll("prepared", null, null, "off") }), offer({ roll: roll("waiting") }),
    offer({ roll: { ...roll("due"), at: 5 } }), offer({ roll: roll("prepared") }), { ...prepared, roll: roll("due") }]) {
    assert.equal(says(o), null, JSON.stringify(o.roll));
  }
  assert.equal(soundRoll(roll("waiting", "1.4 holds no finished ticket yet.")), true);
  assert.equal(rollSays(offer({ roll: roll("waiting", "The patch release goes first.") }), null, now), "Rolls on its own once it is done: The patch release goes first.");
  // On the board, by the page's clock.
  const b = board(state({ releases: { ...releases, release: { minor: offer({ roll: roll("due") }), patch: auto } }, sheet: { kind: "milestones", plan: null } }), null, now, z);
  assert.deepEqual([b.presses.next.roll, b.presses.current.roll], ["Done. The version bump is prepared on the next pass.", "Prepared on its own 12 min ago. Approve it to release."]);
});

test("chat and ticket: Debug output is among a ticket's presses only where the setting is on (D17)", () => {
  const view = { issue: 431, title: "Index ticket titles", text: "", stage: "stop", frozen: false, actions: [], logbook: [] };
  const cur = { cid: "c1", n: 431, chat: C("c1", "Index", "ticket", 431), lines: [], missing: false, loading: false, found: null };
  assert.equal(presses(state({ view, cur })).debug, false);
  assert.equal(presses(state({ view, cur, experimental: true })).debug, true);
  const sheet = { kind: "ticket" };
  assert.equal(ticket(state({ view, cur, sheet }), {}, NOW).debug, false);
  assert.equal(ticket(state({ view, cur, sheet, experimental: true }), {}, NOW).debug, true);
});

test("chat and ticket: a view that is not frozen thaws a ticket an older list still has frozen (D16)", () => {
  // The list, read before, has #440 being built; its fresh view says the
  // label was taken off by hand and it is paused now.
  const view = { issue: 440, title: "Footer overlaps the chat", text: "", stage: "stop", frozen: false, actions: [{ kind: "hold", enabled: true }], logbook: [] };
  const cur = { cid: "c1", n: 440, chat: C("c1", "Footer", "ticket", 440), lines: [], missing: false, loading: false, found: null };
  assert.equal(tickets.find((t) => t.n === 440).frozen, true);
  const s = state({ view, cur, sheet: { kind: "ticket" } });
  assert.equal(presses(s).frozen, null);
  assert.equal(progress(s, read(view)).frozen, null);
  const tv = ticket(s, {}, NOW);
  assert.deepEqual([tv.frozen, tv.actions.map((a) => a.enabled)], [null, [true]]);
});

test("a plugin's phase (D32): under Other, named without tehas's prefix; one with no label is the stage phase", () => {
  const phased = T(458, "Audit the export", null, { kind: "tehas:p-audit-review", frozen: true, release: "backlog" });
  const bare = T(459, "Bare", null, { kind: "phase", release: "backlog" }), empty = T(460, "Empty", null, { kind: "tehas:p-", release: "backlog" });
  assert.deepEqual([otherWord(phased), stageNameOf(phased), words(phased)], ["audit-review", "audit-review", "at audit-review"]);
  assert.deepEqual([otherWord(bare), stageNameOf(bare), words(bare)], ["phase", "phase", "at phase"]);
  assert.equal(otherWord(empty), "tehas:p-", "a label with no name is the word as it came");
  assert.equal(otherWord({ stage: null, kind: "tehas:p- x" }), "tehas:p- x");
  assert.equal(otherWord({ stage: null, kind: "tehas:p-<b>" }), null);
  const s = state({ tickets: tickets.concat([phased, bare]) });
  const t = mega({ ...s, mega: "tasks" }, {}, NOW);
  assert.deepEqual(t.cols[7].rows.map((r) => [r.n, r.w]), [[458, "audit-review"], [459, "phase"]]);
  const row = list({ ...s, list: { kind: "tasks", sort: "stage", dir: "asc" } }, {}, NOW).rows.find((r) => r.cells[0] === "#458");
  assert.deepEqual([row.cells[2], row.cells[5]], [{ tag: "audit-review", cls: "obeya-s-other" }, "at audit-review"]);
  const units = [458, 459].map((n) => ({ pin: { issue: n }, title: "x", tickets: [{ issue: n, stage: "open" }] }));
  const b = board({ ...s, sheet: { kind: "milestones" }, releases: factory(null, { ...releases, slots: releases.slots.map((x) => (x.slot === "backlog" ? { ...x, units: x.units.concat(units) } : x)) }).releases }, {}, NOW);
  const cards = b.cols.flatMap((c) => c.work).flatMap((u) => u.cards);
  assert.deepEqual([458, 459].map((n) => cards.find((c) => c.n === n).frozen), [true, false], "a phase's card is frozen, as built");
});

test("a stage Obeya does not know (D28): the ticket is kept, under Other, named by its word", () => {
  const phased = T(458, "Spec for the export", null, { kind: "spec-review", release: "backlog" }), odd = T(459, "Odd", null, { kind: "<b>", release: "backlog" });
  const s = state({ tickets: tickets.concat([phased, odd]) });
  const t = mega({ ...s, mega: "tasks" }, {}, NOW);
  assert.equal(t.cols.length, 8);
  assert.deepEqual([t.cols[7].k, t.cols[7].name, t.cols[7].n], ["other", "Other", 2]);
  assert.deepEqual(t.cols[7].rows.map((r) => [r.n, r.w]), [[458, "spec-review"], [459, "Unreadable"]]);
  assert.equal(t.open, 8);
  assert.equal(topbar(s).open, 8);
  assert.deepEqual(dock(s).tasks.map((x) => x.k).slice(-1), ["other"]);
  assert.equal(mega(state({ mega: "tasks" }), {}, NOW).cols.length, 7, "no Other while no ticket is in one");
  assert.ok(!dock(state()).tasks.some((x) => x.k === "other"));
  const all = list({ ...s, list: { kind: "tasks", sort: "stage", dir: "asc" } }, {}, NOW);
  const row = all.rows.find((r) => r.cells[0] === "#458");
  assert.deepEqual(row.cells[2], { tag: "spec-review", cls: "obeya-s-other" });
  assert.equal(row.cells[5], "at spec-review");
  assert.deepEqual(all.rows.slice(-2).map((r) => r.cells[0]), ["#458", "#459"], "after the known stages");
  const only = list({ ...s, list: { kind: "stage", stage: "other", sort: "n", dir: "asc" } }, {}, NOW);
  assert.equal(only.title, "Other");
  assert.deepEqual(only.rows.map((r) => r.cells[0]), ["#458", "#459"]);
  const b = board({ ...s, sheet: { kind: "milestones" }, releases: factory(null, { ...releases, slots: releases.slots.map((x) => (x.slot === "backlog" ? { ...x, units: x.units.concat([{ pin: { issue: 458 }, title: "Spec", tickets: [{ issue: 458, stage: "open" }] }]) } : x)) }).releases }, {}, NOW);
  const card = b.cols.flatMap((c) => c.work).flatMap((u) => u.cards).find((c) => c.n === 458);
  assert.deepEqual([card.stage, card.words], ["other", "at spec-review"]);
});
