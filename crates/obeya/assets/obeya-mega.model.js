// The mega menus' model: three rows a column, "View all" for the rest. Pure.
import { STAGES, chatKind, chatState, chatTitle, currentSays, isEpic, isWizard, segs, short, stageKey, stageNameOf, words } from "./obeya-text.js";
import { ticketOf } from "./obeya-store.js";

const ROWS = 3;
/** @type {Record<string, string>} */
const ABOUT = { idea: "Not in line yet", queue: "Waiting for a free lane", plan: "A blueprint is being drawn", build: "Being built right now", review: "Waiting for a person to merge", stop: "Paused, needs a look", ship: "Finished in this release", other: "A stage of this factory's own" };

/** The tickets of a release in the factory's order, the finished last. @param {import("./obeya-store.js").State} s @param {any} slot */
export function inRelease(s, slot) {
  /** @type {number[]} */
  const ns = (slot.units || []).flatMap((/** @type {any} */ u) => u.tickets.map((/** @type {any} */ t) => t.issue));
  const ts = ns.map((n) => ticketOf(s, n) || { n, title: "", stage: "queue", kind: "" });
  return ts.filter((t) => t.stage !== "ship").concat(ts.filter((t) => t.stage === "ship"));
}

/** @param {import("./obeya-store.js").State} s @param {DOMStringMap} _p @param {number} now */
export function model(s, _p, now) {
  const which = s.mega, ts = s.tickets || [], r = s.releases || {};
  const slots = r.slots || [];
  /** @type {any} */
  const m = { which, ready: false, anchors: s.anchors, down: !s.readable && which !== "pins" };
  if (m.down) return m;
  if (which === "tasks" && s.tickets) {
    // Other only while a ticket is in a stage Obeya does not know (D28).
    const keys = STAGES.concat(ts.some((t) => stageKey(t) === "other") ? [["other", "Other"]] : []);
    const cols = keys.map(([k, name]) => {
      const here = ts.filter((t) => stageKey(t) === k);
      return { k, name, about: ABOUT[k], n: here.length, rows: here.slice(0, ROWS).map((t) => ({ n: t.n, title: t.title, w: k === "other" ? stageNameOf(t) : "" })) };
    });
    const next = slots.find((/** @type {any} */ x) => x.slot === "next");
    Object.assign(m, { ready: true, open: ts.filter((t) => t.stage !== "ship").length, toward: next ? next.title || "" : "", cols });
  }
  if (which === "milestones" && s.noReleases) Object.assign(m, { ready: true, lead: "Below, the releases and the tickets in each.", cols: [], none: s.noReleases });
  else if (which === "milestones" && s.tickets && s.releases) {
    const cols = slots.map((/** @type {any} */ x) => {
      const here = inRelease(s, x), sg = segs(here);
      return { slot: x.slot, title: x.title || (x.slot === "current" ? "No release yet" : "Cannot read this release"), segs: sg.map(([c, n]) => [c, n]), done: sg[0][1], total: here.length,
        rows: here.slice(0, ROWS).map((t) => ({ n: t.n, title: t.title, stage: t.stage, words: words(t) })) };
    });
    const cur = slots.find((/** @type {any} */ x) => x.slot === "current");
    Object.assign(m, { ready: true, lead: currentSays(cur && cur.title) + "Below, the releases and the tickets in each.", cols });
  }
  if (which === "pins") {
    const cards = s.pins.map((cid) => s.chats.find((c) => c.cid === cid)).filter(Boolean).map((c) => {
      const chat = /** @type {import("./obeya-store.js").Chat} */ (c), [kind, cls] = chatKind(chat);
      return { cid: chat.cid, kind, cls, n: isWizard(chat) ? chat.filed : chat.ticket, epic: isEpic(chat) || !!chat.joined,
        chip: chat.draft === "open" || chat.draft === "kept" ? "Draft" : "New", title: chat.title || "New chat", name: chatTitle(chat),
        state: chatState(chat), when: chat.unread ? "New: " + chat.unread : short(chat.at, now), unread: !!chat.unread, current: chat.cid === s.cur.cid };
    });
    Object.assign(m, { ready: true, cards });
  }
  return m;
}
