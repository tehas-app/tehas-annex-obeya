// The Milestones board's model: current, next and the backlog in the
// factory's order, an epic framed as one, the finished last; with a plan,
// the plan's board and what it moves. Pure.
import { DOWN, minor, segs, words } from "./obeya-text.js";
import { ticketOf } from "./obeya-store.js";

const SLOTS = ["current", "next", "backlog"];

/** @param {any} pin */
export const pinKey = (pin) => (pin.epic ? "e" + pin.epic : "t" + pin.issue);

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
  const title = (/** @type {string} */ slot) => (slots.find((x) => x.slot === slot) || {}).title || slot;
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
    return { slot, title: title(slot), open: rank, segs: segs(all).map(([c, n]) => [c, n]), units, done };
  });
  return {
    open: true, cols, live: r.live ? r.live.title : null, backlog: title("backlog"), save: s.sheet.save || "idle",
    planning: !!s.busy.plan, applying: !!s.busy.apply, preview: !!plan,
    moved: plan ? plan.moved : 0, urgent: plan ? plan.urgent : 0,
    releases: SLOTS.map((x) => ({ slot: x, label: minor(title(x)) })),
  };
}
