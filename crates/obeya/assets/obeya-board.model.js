// The Milestones board's model: current (the latest release, which takes
// patches), next (the one worked toward) and the backlog in the factory's
// order, an epic framed as one, the finished last; with a plan, the plan's
// board and what it moves. Pure.
import { DOWN, PATCHES_ONLY, ago, currentSays, minor, segs, words } from "./obeya-text.js";
import { ticketOf } from "./obeya-store.js";

const SLOTS = ["current", "next", "backlog"];

/** What Auto release does, in a plan's banner: it deals into next only. @param {number} urgent */
const autoSays = (urgent) => (urgent ? urgent + " urgent ticket" + (urgent === 1 ? " goes" : "s go") + " first; the" : "The")
  + " rest follow in their order, into the next release while it has room for ten. The current release stays as it is, and so does work under way. Nothing is saved until you apply.";
const AUTO_TITLE = "Propose a plan for the next release: urgent tickets first, then the rest in their order, up to ten open tickets";

/** @param {any} pin */
export const pinKey = (pin) => (pin.epic ? "e" + pin.epic : "t" + pin.issue);

/**
 * Where a unit let go lands: its place in the column it was dropped on, or
 * null when that is where it already was. `before` is the unit it was let
 * go above, or the column's length for its end.
 * @param {{ slot: string, at: number }} from @param {string} slot @param {number} before
 * @returns {number | null}
 */
export function landing(from, slot, before) {
  if (before < 0) return null;
  const at = from.slot === slot && from.at < before ? before - 1 : before;
  return from.slot === slot && from.at === at ? null : at;
}

/**
 * Whether the column `slot` refuses the unit of pin key `key`: an epic
 * never goes into the current release, which takes patches only, unless it
 * is there already and moves within it (D8).
 * @param {any} x the board's model @param {string} key @param {string} slot
 */
export function refuses(x, key, slot) {
  if (slot !== "current" || !key.startsWith("e") || !x.cols) return false;
  const cur = x.cols.find((/** @type {any} */ c) => c.slot === "current");
  return !(cur && cur.units.some((/** @type {any} */ u) => u.key === key));
}

/**
 * What letting go of a lifted unit asks for, read from the board as it is
 * at the drop: the move, or null when the unit is let go where it is, is
 * gone, a plan is shown, or the column refuses it. Frozen work moves too (D5). The unit is found by its pin's key.
 * @param {any} x the board's model @param {string} key
 * @param {{ slot: string, before: number }} aim the column it was let go on and the unit it went before
 * @returns {{ pin: any, to: string, at: number } | null}
 */
export function dropOf(x, key, aim) {
  if (!x.cols || x.preview || refuses(x, key, aim.slot)) return null;
  for (const c of x.cols) {
    const at = c.units.findIndex((/** @type {any} */ u) => u.key === key);
    if (at < 0) continue;
    const u = c.units[at], to = landing({ slot: c.slot, at }, aim.slot, aim.before);
    return to == null ? null : { pin: u.pin, to: aim.slot, at: to };
  }
  return null;
}

/** An industry before the release presses sends none (D10). */
export const NO_PRESSES = "This factory cannot make releases from here yet.";
/** Presses that do not read are off, never on. */
export const PRESSES_UNREAD = "The release presses cannot be read now.";
const GROUPS = [["feature", "Features"], ["bug", "Bugs"], ["chore", "Chores"], ["other", "Other"]];
/** A UAT preview's state, in plain words. @type {Record<string, string>} */
const UAT_WORDS = { building: "it is being built", starting: "it is starting", pending: "it waits to start", waiting: "it waits to start", queued: "it waits to start", failed: "it failed to start", stopped: "it is stopped" };

/** @param {any} c */
const can = (c) => !!c && typeof c === "object" && typeof c.can === "boolean" && (c.why === null || typeof c.why === "string") && (c.can || !!c.why);
/**
 * Whether a release kind as industry offers it reads whole: every key there,
 * and a prepared one names its version bump.
 * @param {any} o
 */
export function soundOffer(o) {
  if (!o || typeof o !== "object" || !["none", "prepared"].includes(o.state) || !can(o.prepare) || !can(o.release)) return false;
  if (!(o.version === null || typeof o.version === "string") || !(o.notes === null || typeof o.notes === "string") || !Array.isArray(o.changes)) return false;
  if (!o.changes.every((/** @type {any} */ c) => c && Number.isInteger(c.issue) && typeof c.title === "string" && typeof c.kind === "string")) return false;
  const pull = o.pull === null || (o.pull && Number.isInteger(o.pull.number) && typeof o.pull.url === "string");
  return !!pull && (o.state === "none" || !!o.pull) && (o.uat === null || (!!o.uat && typeof o.uat === "object" && typeof o.uat.state === "string"));
}

/** An http or https address, else null. @param {any} u */
const web = (u) => { try { return typeof u === "string" && /^https?:$/.test(new URL(u).protocol) ? u : null; } catch { return null; } };

const ROLL_STATES = ["off", "waiting", "due", "prepared"];
/**
 * Whether an offer's release roll reads whole (D13, tehas-industry#1512).
 * One that does not is left out, never taken as on.
 * @param {any} r
 */
export const soundRoll = (r) => !!r && typeof r === "object" && ["off", "prepare"].includes(r.mode) && ROLL_STATES.includes(r.state) && (r.at === null || typeof r.at === "string")
  && (r.why === null || typeof r.why === "string") && (r.state === "off" || r.mode === "prepare") && (r.state !== "waiting" || !!r.why);
/** " 12 min ago", or nothing when the roll gives no time that reads. @param {any} r @param {number} now */
const rollAgo = (r, now) => { const t = Date.parse(r.at || ""); return Number.isNaN(t) ? "" : " " + ago(t, now); };

/**
 * The quiet line under a press of a factory whose releases roll forward on
 * their own: why it waits, that it is done, or that it was prepared on its
 * own. A why the press already says under it is not said twice. A factory
 * that does not roll says nothing.
 * @param {any} o a sound offer @param {string | null} why what the press says under it @param {number} now
 */
export function rollSays(o, why, now) {
  const r = o.roll;
  if (!soundRoll(r) || r.mode !== "prepare") return null;
  if (r.state === "waiting") return "Rolls on its own once it is done" + (r.why === why ? "." : ": " + r.why);
  if (r.state === "due" && o.state === "none") return "Done. The version bump is prepared on the next pass.";
  if (r.state === "prepared" && o.state === "prepared" && r.auto !== false) return "Prepared on its own" + rollAgo(r, now) + ". Approve it to release.";
  return null;
}

/**
 * A release press on Milestones (D10): "minor" on next's head, "patch" on
 * current's. Always there; on only when it can be prepared now, or, once
 * prepared, to open what Approve shows. `rel` is the board's `release`,
 * undefined from an industry before the presses, null when it did not read.
 * @param {any} rel @param {"minor" | "patch"} kind @param {boolean} [busy] @param {number} [now]
 */
export function pressOf(rel, kind, busy = false, now = 0) {
  const word = kind === "minor" ? "release" : "patch", o = rel && typeof rel === "object" ? rel[kind] : null;
  if (!soundOffer(o)) return { kind, label: "Prepare " + word, on: false, busy: false, why: rel === undefined ? NO_PRESSES : PRESSES_UNREAD, roll: null, approve: null };
  // A minor is named by its minor, 0.11; a patch whole, 0.10.1.
  const v = o.version ? (kind === "minor" ? o.version.split(".").slice(0, 2).join(".") : o.version) : "";
  const prepared = o.state === "prepared", name = word + (v ? " " + v : "");
  const on = prepared || o.prepare.can, why = on ? null : o.prepare.why;
  return { kind, label: (prepared ? "Approve " : "Prepare ") + name, name, version: o.version || v, on: on && !busy, busy, why, roll: rollSays(o, why, now),
    approve: prepared ? approveOf(o, kind, name, now) : null };
}

/**
 * What the Approve dialog shows of a prepared release: its version bump,
 * whether it was prepared on its own, the changelog grouped, the notes, its
 * UAT preview, and whether it can be released now.
 * @param {any} o @param {"minor" | "patch"} kind @param {string} name @param {number} [now]
 */
export function approveOf(o, kind, name, now = 0) {
  const r = o.roll, auto = soundRoll(r) && r.mode === "prepare" && r.state === "prepared" && r.auto !== false ? "The version bump was prepared on its own" + rollAgo(r, now) + ", once the release was done." : null;
  const groups = GROUPS.map(([k, label]) => ({ label, lines: o.changes.filter((/** @type {any} */ c) => (GROUPS.some(([g]) => g === c.kind) ? c.kind : "other") === k).map((/** @type {any} */ c) => ({ n: c.issue, title: c.title })) }))
    .filter((g) => g.lines.length);
  const url = o.uat ? web(o.uat.url) : null, state = o.uat ? String(o.uat.state) : "";
  return { kind, title: "Approve " + name, version: o.version, pull: { number: o.pull.number, url: web(o.pull.url) }, groups, notes: o.notes || null,
    uat: url, uatSays: url ? null : "The UAT preview is not up yet" + (!state ? "." : UAT_WORDS[state] ? ": " + UAT_WORDS[state] + "." : ": its state is " + state.replace(/[_-]+/g, " ") + "."),
    can: o.release.can, why: o.release.can ? null : o.release.why, rolls: kind === "minor", auto };
}

/** @param {import("./obeya-store.js").State} s @param {any} [_props] @param {number} [now] */
export function model(s, _props, now = 0) {
  if (!s.sheet || s.sheet.kind !== "milestones") return { open: false };
  const r = s.releases, plan = s.sheet.plan;
  if (!s.readable) return { open: true, loading: false, error: DOWN };
  // A factory that plans no releases has an empty board, in industry's words.
  if (s.noReleases) return { open: true, loading: false, error: "", none: s.noReleases };
  if (!r || !r.slots) return { open: true, loading: !s.releasesError, error: s.releasesError || "" };
  /** @type {any[]} */
  const slots = r.slots;
  /** @type {Record<string, string>} */
  const was = {};
  for (const x of slots) for (const u of x.units) for (const t of u.tickets) was[t.issue] = x.slot;
  /** @type {Record<string, any>} */
  const shown = {};
  for (const x of slots) for (const u of x.units) shown[pinKey(u.pin)] = u;
  const named = (/** @type {string} */ slot) => (slots.find((x) => x.slot === slot) || {}).title || null;
  const title = (/** @type {string} */ slot) => named(slot) || (slot === "current" ? "No release yet" : slot);
  // Before the first release there is no current release to move to.
  const releases = SLOTS.filter((x) => named(x) || x !== "current").map((x) => ({ slot: x, label: minor(title(x)) }));
  let rank = 0;
  const cols = SLOTS.map((slot) => {
    /** @type {any[]} */
    const src = plan ? plan.plan.board[slot] || [] : (slots.find((x) => x.slot === slot) || { units: [] }).units;
    /** @type {any[]} */
    const done = [];
    rank = 0;
    const units = src.map((u) => {
      const head = shown[pinKey(u.pin)] || u, epic = u.pin.epic || null, frozen = !!head.frozen;
      /** @type {any[]} */
      const tickets = u.tickets.map((/** @type {any} */ x) => {
        const t = ticketOf(s, x.issue), stage = t ? t.stage : x.stage === "finished" ? "ship" : "queue";
        return { n: x.issue, title: t ? t.title : x.title || "", stage, words: t ? words(t) : "", urgent: !!x.urgent, frozen: !!(t && t.frozen && (stage === "plan" || stage === "build")),
          from: plan && was[x.issue] !== slot ? minor(title(was[x.issue] || "")) : null };
      });
      done.push(...tickets.filter((t) => t.stage === "ship"));
      return { pin: u.pin, key: pinKey(u.pin), epic, title: head.title || "", frozen, pinned: !!head.pinned, all: tickets.length, fin: tickets.filter((t) => t.stage === "ship").length,
        cards: tickets.filter((t) => t.stage !== "ship").map((t) => ({ ...t, rank: ++rank })) };
    }).filter((u) => u.cards.length);
    const all = units.flatMap((u) => u.cards).concat(done);
    // An epic's release is never current unless it is there (D8).
    return { slot, title: title(slot), open: rank, segs: segs(all).map(([c, n]) => [c, n]), units, done, epicReleases: slot === "current" ? releases : releases.filter((r) => r.slot !== "current") };
  });
  return {
    open: true, cols, save: s.sheet.save || "idle", patchesOnly: PATCHES_ONLY,
    lead: currentSays(named("current")) + "Drag tickets to set their order: it is the order the factory works in. An epic moves and ships as one. New tickets join the backlog, " + title("backlog") + ", at the end.",
    planning: !!s.busy.plan, applying: !!s.busy.apply, preview: !!plan, autoTitle: AUTO_TITLE,
    moved: plan ? plan.moved : 0, urgent: plan ? plan.urgent : 0, plan: plan && plan.moved ? autoSays(plan.urgent) : "Nothing would move.",
    releases,
    // The release presses on the heads of next and current (D10).
    presses: { next: pressOf(r.release, "minor", !!s.busy["release:minor"], now), current: pressOf(r.release, "patch", !!s.busy["release:patch"], now) },
  };
}
