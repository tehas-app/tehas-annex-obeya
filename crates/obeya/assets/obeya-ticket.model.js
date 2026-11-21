// The ticket view's model: industry's view of the ticket in Obeya's words,
// or the chat's draft before it is filed. Text comes rendered by the one
// Markdown renderer. Pure.
import { render } from "./obeya-markdown.js";
import { ago, closeReasons, closedOf, closedStages, fileLabel, minor, shapedWith, stageName, tryIt, words } from "./obeya-text.js";
import { refs, ticketOf } from "./obeya-store.js";
import { stages } from "./obeya-progress.js";

/** @type {Record<string, string>} */
const PRESS = { retry: "Try again", start: "Approve", top: "Move to the front", hold: "Hold", release: "Lift the hold", plan: "Ask for a blueprint", refine: "Refine", close: "Close ticket" };
/** The presses the frozen rule rules out (A13, D5): a hold and its lifting. Moves stay the person's; the others are industry's call alone, by its own enabled flag. */
const FROZEN = ["hold", "release"];
/** @type {Record<string, string>} */
const PILL = { done: "done", ship: "done", build: "run", plan: "run", stop: "ask", review: "wait", queue: "go" };

/** @param {import("./obeya-store.js").State} s @param {DOMStringMap} _p @param {number} now */
export function model(s, _p, now) {
  if (!s.sheet || s.sheet.kind !== "ticket") return { open: false };
  const c = s.cur.chat, R = refs(s);
  const n = c ? (c.kind === "wizard" ? c.filed : c.ticket) : s.cur.n;
  if (!n) {
    const l = [...s.cur.lines].reverse().find((x) => x.draft), d = l && l.draft;
    if (!d) return { open: true, loading: true, title: c ? c.title || "" : "" };
    // A draft a plugin shaped is filed from its card in the chat, where its
    // whole text shows with the label; this view shows sub-tickets by title.
    const on = d.split ? d.subs.filter((/** @type {any} */ x) => x.on).length : 0, shaped = shapedWith(d.shaped && d.shaped.labels);
    return { open: true, draft: true, seq: l ? l.seq : 0, title: d.title, kind: d.kind === "problem" ? ["Problem", "obeya-k-ask"] : ["Idea", "obeya-k-wizard"], login: s.login,
      html: render(d.body || "", shaped ? { ...R, links: false } : R) + (d.epic ? "<h4>Part of</h4><p>#" + d.epic + "</p>" : ""), subs: d.split ? d.subs.map((/** @type {any} */ x) => ({ title: x.title, on: x.on })) : null,
      file: shaped ? null : fileLabel(d.epic, on), shaped, busy: !!(c && s.busy["file:" + c.cid]), can: s.canFile && s.readable };
  }
  const t = ticketOf(s, n), v = s.view && s.view.issue === n ? s.view : null;
  /** @type {any} */
  const m = { open: true, n, epic: !!(t && t.isEpic) || (c ? c.kind === "epic" || !!c.joined : false), title: (v && v.title) || (t && t.title) || (c && c.title) || "#" + n, loading: !v || !s.readable, down: s.down || !s.readable };
  if (m.loading) return m;
  const stage = v.stage || (t && t.stage) || "queue", frozen = !!(v.frozen || (t && t.frozen));
  const link = ((v.progress && v.progress.detail && v.progress.detail.rows) || []).flat().find((/** @type {any} */ p) => p.kind === "link");
  // A closed ticket (D15) has left the line: its stages have no current
  // one, no place in line and no fact, and its view no detail.
  const closed = closedOf(v);
  Object.assign(m, {
    url: v.url || (t && t.url) || "", pill: closed ? "done" : PILL[stage] || "go", says: closed ? closed.says : t ? words(t) : (v.state && v.state.says) || stageName(stage), author: t ? t.author : "",
    html: render(v.text || "", R), stages: m.epic ? null : closed ? closedStages(stages(v, stage)) : stages(v, stage).map((x, i) => ({ ...x, small: v.progress && v.progress.stages && v.progress.stages[i] && v.progress.stages[i].fact ? v.progress.stages[i].fact.text : x.small })),
    detail: !closed && v.progress && v.progress.detail ? { tone: v.progress.detail.tone, rows: (v.progress.detail.rows || []).map((/** @type {any[]} */ row) => row.map((p) => (p.kind === "since" ? { kind: "since", pre: p.pre, minutes: Math.max(1, Math.round((now / 1000 - p.at) / 60)) } : p))), ticks: v.progress.detail.ticks || null } : null,
    frozen: frozen ? (stage === "plan" ? "planned" : stage === "build" ? "built" : "epic") : null,
    actions: m.epic ? null : (v.actions || []).filter((/** @type {any} */ a) => PRESS[a.kind] && (a.kind !== "close" || closeReasons(a))).map((/** @type {any} */ a) => ({ kind: a.kind, label: PRESS[a.kind], primary: a.kind === "retry" || a.kind === "start", enabled: a.enabled !== false && !(frozen && FROZEN.includes(a.kind)), why: a.why || null, busy: !!s.busy["act:" + n + ":" + a.kind], reasons: a.kind === "close" ? closeReasons(a) : null })),
    question: v.question && v.question.choices ? v.question.choices.map((/** @type {string} */ q) => ({ label: q, busy: !!s.busy["act:" + n + ":answer:" + q], why: v.question.why || null })) : null,
    ask: v.millwright && v.millwright.ask ? { question: v.millwright.ask.question, options: v.millwright.ask.answers ? v.millwright.ask.options || [] : [] } : null,
    acts: v.millwright && v.millwright.acts ? v.millwright.acts.map((/** @type {any} */ a) => a.what) : [],
    pr: stage === "review" && link ? link.href : null,
    tryIt: stage === "review" ? tryIt(v.tryIt || (t && t.tryIt)) : null,
    release: stage !== "ship" && t && t.release && !m.epic ? t.release : null,
    // A ticket in a release can be found on the board; one in an epic ships
    // with its epic, so it has no release of its own to choose.
    inRelease: !!(t && t.release),
    ships: t && t.epic && t.release ? { epic: t.epic, in: minor((((s.releases || {}).slots || []).find((/** @type {any} */ x) => x.slot === t.release) || {}).title || t.release) } : null,
    releases: ((s.releases || {}).slots || []).filter((/** @type {any} */ x) => x.title).map((/** @type {any} */ x) => ({ slot: x.slot, label: minor(x.title) + " (" + x.slot + ")" })),
    parts: (t && t.parts && t.parts.length ? t.parts : []).map((k) => { const p = ticketOf(s, k); return { n: k, title: p ? p.title : "", stage: p ? p.stage : "queue", words: p ? words(p) : "" }; }),
    comments: (v.logbook || []).filter((/** @type {any} */ e) => e.kind !== "opened" && e.kind !== "closed").map((/** @type {any} */ e) => ({ who: e.who || "", at: ago(e.at, now), html: render(e.text || "", R), bot: /\[bot\]$/.test(e.who || "") })),
  });
  return m;
}
