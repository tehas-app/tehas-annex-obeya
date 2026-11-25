// The ticket view's model: industry's view of the ticket in Obeya's words,
// or the chat's draft before it is filed. Text comes rendered by the one
// Markdown renderer. Pure.
import { render } from "./obeya-markdown.js";
import { ago, closed as closedEntry, closedOf, closedStages, fileLabel, frozenAs, inReview, isEpic, isWizard, minor, opened, shapedWith, shipped, stageName, ticketPresses, tryIt, words } from "./obeya-text.js";
import { placeOf, places, refs, ticketOf } from "./obeya-store.js";
import { stages } from "./obeya-progress.js";
/** @import { TicketModel } from "./obeya-types" */

/** @type {Record<string, string>} */
const PILL = { done: "done", ship: "done", build: "run", plan: "run", stop: "ask", review: "wait", idea: "wait", queue: "go" };
// Said where the pull requests would be when industry could not read them:
// it then sends none, which is not that there are none.
const PULLS_UNREAD = "The pull requests cannot be read now.";

/** @param {import("./obeya-store.js").State} s @param {unknown} _p @param {number} now @returns {TicketModel} */
export function model(s, _p, now) {
  if (!s.sheet || s.sheet.kind !== "ticket") return { open: false };
  const c = s.cur.chat, R = refs(s);
  const n = c ? (isWizard(c) ? c.filed : c.ticket) : s.cur.n;
  if (!n) {
    const l = [...s.cur.lines].reverse().find((x) => x.draft), d = l && l.draft;
    if (!d) return { open: true, loading: true, title: c ? c.title || "" : "" };
    // A draft a plugin shaped is filed from its card in the chat, where its
    // whole text shows with the label; this view shows sub-tickets by title.
    const on = d.split ? d.subs.filter((x) => x.on).length : 0, shaped = shapedWith(d.shaped && d.shaped.labels);
    return { open: true, draft: true, seq: l ? l.seq : 0, title: d.title, kind: d.kind === "problem" ? ["Problem", "obeya-k-ask"] : ["Idea", "obeya-k-wizard"], login: s.login,
      html: render(d.body || "", shaped ? { ...R, links: false } : R) + (d.epic ? "<h4>Part of</h4><p>#" + d.epic + "</p>" : ""), subs: d.split ? d.subs.map((x) => ({ title: x.title, on: x.on })) : null,
      file: shaped ? null : fileLabel(d.epic, on), shaped, busy: !!(c && s.busy["file:" + c.cid]), can: s.canFile && s.readable };
  }
  const t = ticketOf(s, n), v = s.view && s.view.issue === n ? s.view : null;
  const m = { open: /** @type {const} */ (true), n, epic: !!(t && t.isEpic) || (c ? isEpic(c) || !!c.joined : false), title: (v && v.title) || (t && t.title) || (c && c.title) || "#" + n, down: !!s.down || !s.readable };
  if (!v || !s.readable) return { ...m, loading: true };
  // The view's own word on frozen, read with its state, before an older row's.
  const stage = v.stage || (t && t.stage) || "queue", frozen = "frozen" in v ? !!v.frozen : !!(t && t.frozen);
  const ps = ticketPresses(v, n, frozen, s.busy);
  const d = v.detail, link = ((d && d.rows) || []).flat().find((p) => p.kind === "link");
  // A closed ticket (D15) has left the line: its stages have no current
  // one, no place in line and no fact, and its view no detail.
  const closed = closedOf(v);
  return { ...m, loading: false,
    url: v.url || (t && t.url) || "", pill: closed ? "done" : PILL[stage] || "go", says: closed ? closed.says : t ? words(t) : (v.state && v.state.says) || stageName(stage), author: t ? t.author : "",
    html: render(v.text || "", R), stages: m.epic ? null : closed ? closedStages(stages(v, stage)) : stages(v, stage).map((x, i) => ({ ...x, small: v.stages?.[i]?.fact ? v.stages[i].fact.text : x.small })),
    detail: !closed && d ? { tone: d.tone, rows: (d.rows || []).map((row) => row.map((p) => (p.kind === "since" ? { kind: "since", pre: p.pre, minutes: Math.max(1, Math.round((now / 1000 - Number(p.at)) / 60)) } : p))), ticks: d.ticks || null } : null,
    frozen: frozen ? frozenAs(stage) : null,
    actions: m.epic ? null : ps.actions, question: ps.question, stale: m.epic ? null : ps.stale,
    ask: v.ask, acts: v.acts,
    pr: inReview(stage) && link ? link.href : null, pulls: v.changes_unread ? PULLS_UNREAD : null,
    tryIt: !shipped(stage) ? tryIt(v.tryIt || (t && t.tryIt)) : null,
    release: !shipped(stage) && t && t.release && !m.epic ? t.release : null,
    // A ticket in a release can be found on the board; one in an epic ships
    // with its epic, so it has no release of its own to choose.
    inRelease: !!(t && t.release),
    // The ticket's debug output, only where the setting is on (D17).
    debug: !!s.experimental && !m.epic,
    ships: t && t.epic && t.release ? { epic: t.epic, in: minor(placeOf(s, t.release)?.title || t.release) } : null,
    releases: places(s).filter((x) => x.title).map((x) => ({ slot: x.slot, label: minor(x.title) + " (" + x.slot + ")" })),
    parts: (t && t.parts && t.parts.length ? t.parts : []).map((k) => { const p = ticketOf(s, k); return { n: k, title: p ? p.title : "", stage: p ? p.stage : "queue", words: p ? words(p) : "" }; }),
    comments: v.log.filter((e) => !opened(e) && !closedEntry(e)).map((e) => ({ who: e.who || "", at: ago(e.at, now), html: render(e.text || "", R), bot: /\[bot\]$/.test(e.who || "") })),
  };
}
