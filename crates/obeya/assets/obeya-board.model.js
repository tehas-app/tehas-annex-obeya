// The Milestones board's model: current (the latest release, which takes
// patches), next (the one worked toward) and the backlog in the factory's
// order, an epic framed as one, the finished last; with a plan, the plan's
// board and what it moves. Pure.
import { DOWN, PATCHES_ONLY, currentSays, minor, segs, words } from "./obeya-text.js";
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
 * is there already and moves within it (D6).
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
 * gone, a plan is shown, or the column refuses it. Frozen work moves too (D4). The unit is found by its pin's key.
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

/** @param {import("./obeya-store.js").State} s */
export function model(s) {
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
    // An epic's release is never current unless it is there (D6).
    return { slot, title: title(slot), open: rank, segs: segs(all).map(([c, n]) => [c, n]), units, done, epicReleases: slot === "current" ? releases : releases.filter((r) => r.slot !== "current") };
  });
  return {
    open: true, cols, save: s.sheet.save || "idle", patchesOnly: PATCHES_ONLY,
    lead: currentSays(named("current")) + "Drag tickets to set their order: it is the order the factory works in. An epic moves and ships as one. New tickets join the backlog, " + title("backlog") + ", at the end.",
    planning: !!s.busy.plan, applying: !!s.busy.apply, preview: !!plan, autoTitle: AUTO_TITLE,
    moved: plan ? plan.moved : 0, urgent: plan ? plan.urgent : 0, plan: plan && plan.moved ? autoSays(plan.urgent) : "Nothing would move.",
    releases,
  };
}
