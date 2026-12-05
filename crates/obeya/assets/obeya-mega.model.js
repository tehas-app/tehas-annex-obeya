// The mega menus' model: three rows a column, "View all" for the rest. Pure.
import { STAGES, shipped, stageKey, stageNameOf, words } from "./obeya-stage-words.js";
import { chatKind, chatState, chatTitle, isEpic, isWizard } from "./obeya-chat-words.js";
import { currentSays, isCurrent, isNext, segs, short, releasesSaid } from "./obeya-text.js";
import { places, ticketOf } from "./obeya-store.js";
/** @import { Chat, Mega, Slot, State } from "./obeya-types" */

const ROWS = 3;
/** @type {Record<string, string>} */
const ABOUT = { idea: "Not in line yet", queue: "Waiting for a free lane", plan: "A blueprint is being drawn", build: "Being built right now", review: "Waiting for a person to merge", stop: "Paused, needs a look", ship: "Finished in this release", other: "A stage of this factory's own" };

/** The tickets of a release in the factory's order, the finished last. @param {State} s @param {Slot} slot */
export function inRelease(s, slot) {
  /** @type {number[]} */
  const ns = slot.work.flatMap((u) => u.tickets.map((t) => t.issue));
  const ts = ns.map((n) => ticketOf(s, n) || { n, title: "", stage: "queue", kind: "" });
  return ts.filter((t) => !shipped(t.stage)).concat(ts.filter((t) => shipped(t.stage)));
}

/** @param {State} s @param {unknown} _p @param {number} now @returns {Mega} */
export function model(s, _p, now) {
  const which = s.mega, ts = s.tickets || [];
  const slots = places(s);
  const anchors = s.anchors, down = !s.readable && which !== "pins";
  if (down) return { which, ready: false, anchors, down };
  if (which === "tasks" && s.tickets) {
    // Other only while a ticket is in a stage Obeya does not know (D28).
    const keys = STAGES.concat(ts.some((t) => stageKey(t) === "other") ? [["other", "Other"]] : []);
    const cols = keys.map(([k, name]) => {
      const here = ts.filter((t) => stageKey(t) === k);
      return { k, name, about: ABOUT[k], n: here.length, rows: here.slice(0, ROWS).map((t) => ({ n: t.n, title: t.title, w: k === "other" ? stageNameOf(t) : "" })) };
    });
    const next = slots.find((x) => isNext(x.slot));
    return { which, ready: true, anchors, down, open: ts.filter((t) => !shipped(t.stage)).length, toward: next ? next.title || "" : "", cols };
  }
  const none = s.noReleases || releasesSaid(s.releasesError);
  if (which === "milestones" && none) return { which, ready: true, anchors, down, lead: "Below, the releases and the tickets in each.", cols: [], none };
  if (which === "milestones" && s.tickets && s.releases) {
    const cols = slots.map((x) => {
      const here = inRelease(s, x), sg = segs(here);
      return { slot: x.slot, title: x.title || (isCurrent(x.slot) ? "No release yet" : "Cannot read this release"), segs: sg.map(([c, n]) => [c, n]), done: sg[0][1], total: here.length,
        rows: here.slice(0, ROWS).map((t) => ({ n: t.n, title: t.title, stage: t.stage, words: words(t) })) };
    });
    const cur = slots.find((x) => isCurrent(x.slot));
    return { which, ready: true, anchors, down, lead: currentSays(cur && cur.title) + "Below, the releases and the tickets in each.", cols };
  }
  if (which === "pins") {
    const cards = s.pins.map((cid) => s.chats.find((c) => c.cid === cid)).filter(Boolean).map((c) => {
      const chat = /** @type {Chat} */ (c), [kind, cls] = chatKind(chat);
      return { cid: chat.cid, kind, cls, n: isWizard(chat) ? chat.filed : chat.ticket, epic: isEpic(chat) || !!chat.joined,
        chip: chat.draft === "open" || chat.draft === "kept" ? "Draft" : "New", title: chat.title || "New chat", name: chatTitle(chat),
        state: chatState(chat), when: chat.unread ? "New: " + chat.unread : short(chat.at, now), unread: !!chat.unread, current: chat.cid === s.cur.cid };
    });
    return { which, ready: true, anchors, down, cards };
  }
  return { which, ready: false, anchors, down };
}
