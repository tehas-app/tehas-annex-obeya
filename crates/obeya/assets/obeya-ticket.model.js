// The ticket view's model: industry's view of the ticket in Obeya's words,
// or the chat's draft before it is filed. Text comes rendered by the one
// Markdown renderer. Pure.
import { render } from "./obeya-markdown.js";
import { ago, fileLabel, stageName, words } from "./obeya-text.js";
import { refs, ticketOf } from "./obeya-store.js";
import { stages } from "./obeya-progress.js";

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
    const on = d.split ? d.subs.filter((/** @type {any} */ x) => x.on).length : 0;
    return { open: true, draft: true, seq: l ? l.seq : 0, title: d.title, kind: d.kind === "problem" ? ["Problem", "obeya-k-ask"] : ["Idea", "obeya-k-wizard"], login: s.login,
      html: render(d.body || "", R) + (d.epic ? "<h4>Part of</h4><p>#" + d.epic + "</p>" : ""), subs: d.split ? d.subs.map((/** @type {any} */ x) => ({ title: x.title, on: x.on })) : null,
      file: fileLabel(d.epic, on), busy: !!(c && s.busy["file:" + c.cid]), can: s.canFile && s.readable };
  }
  const t = ticketOf(s, n), v = s.view && s.view.issue === n ? s.view : null;
  /** @type {any} */
  const m = { open: true, n, epic: !!(t && t.isEpic) || (c ? c.kind === "epic" || !!c.joined : false), title: (v && v.title) || (t && t.title) || (c && c.title) || "#" + n, loading: !v || !s.readable, down: s.down || !s.readable };
  if (m.loading) return m;
  // The ticket's presses are drawn under the chat's box (obeya-chat.model.js, presses).
  const stage = v.stage || (t && t.stage) || "queue";
  Object.assign(m, {
    url: v.url || (t && t.url) || "", pill: PILL[stage] || "go", says: t ? words(t) : (v.state && v.state.says) || stageName(stage), author: t ? t.author : "",
    html: render(v.text || "", R), stages: m.epic ? null : stages(v, stage).map((x, i) => ({ ...x, small: v.progress && v.progress.stages && v.progress.stages[i] && v.progress.stages[i].fact ? v.progress.stages[i].fact.text : x.small })),
    detail: v.progress && v.progress.detail ? { tone: v.progress.detail.tone, rows: v.progress.detail.rows || [], ticks: v.progress.detail.ticks || null } : null,
    ask: v.millwright && v.millwright.ask ? { question: v.millwright.ask.question, options: v.millwright.ask.answers ? v.millwright.ask.options || [] : [] } : null,
    acts: v.millwright && v.millwright.acts ? v.millwright.acts.map((/** @type {any} */ a) => a.what) : [],
    parts: (t && t.parts && t.parts.length ? t.parts : []).map((k) => { const p = ticketOf(s, k); return { n: k, title: p ? p.title : "", stage: p ? p.stage : "queue", words: p ? words(p) : "" }; }),
    comments: (v.logbook || []).filter((/** @type {any} */ e) => e.kind !== "opened").map((/** @type {any} */ e) => ({ who: e.who || "", at: ago(e.at, now), html: render(e.text || "", R), bot: /\[bot\]$/.test(e.who || "") })),
  });
  return m;
}
