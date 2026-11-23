// The logbook's model: the issue of the chat's filed ticket as the tracker
// has it, from industry's view of it: its state and who opened it, its
// text, then its comments in order. Text comes rendered by the one Markdown
// renderer. Pure.
import { render } from "./obeya-markdown.js";
import { ago, closeWordsOf, closedOf, isWizard, stageName, tryIt, words } from "./obeya-text.js";
import { refs, ticketOf } from "./obeya-store.js";
import { chatAt } from "./obeya-route.js";

/** @type {Record<string, string>} */
const PILL = { ship: "done", build: "run", plan: "run", stop: "ask", review: "wait" };

/**
 * The filed ticket of what is open, whose logbook shows: a ticket's or an
 * epic's chat, a draft once filed, or a ticket opened before its chat is.
 * @param {import("./obeya-store.js").Person} s
 */
export function logOf(s) {
  const c = s.cur.chat;
  return (c ? (isWizard(c) ? c.filed : c.ticket) : s.cur.n) || null;
}

/**
 * A closing in the logbook: who closed it, as what, and the ticket a
 * duplicate duplicates, which opens here.
 * @param {import("./obeya-store.js").State} s @param {any} e @param {number} now
 */
function closing(s, e, now) {
  const of = e.reason === "duplicate" && Number.isInteger(e.of) && e.of > 0 ? e.of : null;
  return { closed: true, who: e.who || "", bot: /\[bot\]$/.test(e.who || ""), at: ago(e.at, now), as: closeWordsOf(e).as, dup: of ? { n: of, href: chatAt(s.base, { n: of }) } : null };
}

/** @param {import("./obeya-store.js").State} s @param {DOMStringMap} _p @param {number} now */
export function model(s, _p, now) {
  const n = logOf(s);
  if (!n || s.logHidden) return { open: false };
  const t = ticketOf(s, n), v = s.view && s.view.issue === n ? s.view : null, R = refs(s);
  /** @type {any} */
  const m = { open: true, n, url: (v && v.url) || (t && t.url) || "", loading: !v, down: !!s.down };
  if (!v) return m;
  const stage = v.stage || (t && t.stage) || "queue", log = /** @type {any[]} */ (v.logbook || []);
  const opened = log.find((e) => e.kind === "opened");
  // A closing (D15): its pill names how.
  const closed = closedOf(v);
  return Object.assign(m, {
    pill: closed ? "done" : PILL[stage] || "go", says: closed ? closed.says : t ? words(t) : (v.state && v.state.says) || stageName(stage),
    by: (opened && opened.who) || (t && t.author) || "", at: opened && opened.at ? ago(opened.at, now) : "",
    labels: (t && Array.isArray(t.labels) ? t.labels : []).filter((l) => typeof l === "string" && l),
    // The pull request's preview while it serves, under the logbook.
    preview: stage !== "ship" ? tryIt(v.tryIt || (t && t.tryIt)) : null,
    html: render(v.text || "", R),
    comments: log.filter((e) => e.kind !== "opened").map((e) => e.kind === "closed" ? closing(s, e, now)
      : { who: e.who || "", bot: /\[bot\]$/.test(e.who || ""), at: ago(e.at, now), html: render(e.text || "", R) }),
  });
}
