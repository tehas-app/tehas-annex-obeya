// The chat's model: its header, the ticket's progress and each line as it
// is drawn, Markdown already rendered (escaped) by the one renderer. Pure.
import { render } from "./obeya-markdown.js";
import { CHANGE, DOWN, fileLabel, minor, ms, tryIt } from "./obeya-text.js";
import { refs, ticketOf } from "./obeya-store.js";
import { stages } from "./obeya-progress.js";

export { refs, stages };

const NUM = ["No", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine", "Ten"];

/** @param {number} at @param {number} now */
function day(at, now) {
  /** @param {number} x */
  const d = (x) => Math.floor((ms(x) - new Date(ms(x)).getTimezoneOffset() * 60000) / 864e5);
  const k = d(now) - d(at);
  return k === 0 ? "Today" : k === 1 ? "Yesterday" : new Date(ms(at)).toLocaleDateString("en-GB", { day: "numeric", month: "long" });
}

/**
 * A ticket chat's progress: the ticket's stages, a frozen ticket's band and
 * the millwright's ask, from industry's view of it once that is read.
 * @param {import("./obeya-store.js").State} s @param {any} v the view, or null
 */
export function progress(s, v) {
  const cur = s.cur, c = cur.chat, tk = ticketOf(s, cur.n || (c && c.kind !== "wizard" ? c.ticket : null));
  if (!tk || !c || c.kind !== "ticket") return null;
  const k = v && v.issue === tk.n && v.millwright && v.millwright.ask;
  return { n: tk.n, stages: stages(v && v.issue === tk.n ? v : null, tk.stage), frozen: tk.frozen ? (tk.stage === "plan" ? "planned" : tk.stage === "build" ? "built" : "epic") : null,
    // Options only where the comment would count (B10).
    ask: k ? { question: k.question, options: (k.answers ? k.options || [] : []).map((/** @type {string} */ o) => ({ text: o, busy: !!s.busy["answer:" + tk.n], off: !s.readable })) } : null };
}

/** @param {import("./obeya-store.js").State} s @param {DOMStringMap} _p @param {number} now */
export function model(s, _p, now) {
  const cur = s.cur, c = cur.chat, R = refs(s), tk = ticketOf(s, cur.n || (c && c.kind !== "wizard" ? c.ticket : null));
  /** @type {any} */
  const m = { mode: cur.missing ? "missing" : cur.loading && !cur.lines.length ? "loading" : !c && !cur.lines.length ? "hello" : "chat", busy: !!(c && c.busy) || !!s.busy["say"], found: cur.found,
    cid: cur.cid || "", helper: c ? c.helper : "" };
  if (m.mode === "hello") {
    const h = new Date(now - s.skew).getHours(), n = s.needs.length, w = (s.tickets || []).filter((t) => t.stage === "build" || t.stage === "plan").length;
    const next = ((s.releases || {}).slots || []).find((/** @type {any} */ x) => x.slot === "next");
    m.hello = {
      greet: h < 12 ? "Good morning" : h < 18 ? "Good afternoon" : "Good evening", login: s.login,
      says: (n ? (NUM[n] || n) + (n === 1 ? " thing needs" : " things need") : "Nothing needs") + " you, and " + (w ? (NUM[w] || w).toString().toLowerCase() + (w === 1 ? " ticket is" : " tickets are") : "no ticket is") + " being worked on.",
      release: next && next.title ? "How is " + minor(next.title) + " going?" : "How is the next release going?",
    };
  }
  if (c) {
    const draft = c.draft === "open" || c.draft === "kept";
    // The filed ticket the chat is about: its id leads the title, and its
    // logbook stands beside the chat.
    const filed = c.kind === "wizard" ? c.filed : c.ticket, ft = ticketOf(s, filed);
    m.topic = { kind: c.kind, n: filed, epic: c.kind === "epic", title: c.title || (tk ? tk.title : "New chat"), cid: c.cid, helper: c.helper, pinned: c.pinned,
      open: c.kind !== "wizard" || draft || !!c.filed, opens: c.kind === "epic" || c.joined ? "Open the epic" : c.kind === "ticket" || c.filed ? "Open the ticket" : "Open the draft",
      when: day(c.at, now), own: c.kind !== "wizard" || !!c.title, busyPin: !!s.busy["pin:" + c.cid],
      // A ticket in a release can be prioritized on Milestones; an epic is moved whole there.
      prio: ft && !ft.isEpic && ft.release && c.kind !== "epic" && !c.joined ? ft.n : null,
      logShow: !!filed && !!s.logHidden };
  }
  m.progress = progress(s, null);
  const lastDraft = Math.max(0, ...cur.lines.filter((l) => l.draft).map((l) => l.seq));
  let prev = "";
  m.lines = cur.lines.map((l) => {
    /** @type {any} */
    const v = { seq: l.seq, who: l.who, key: l.seq || "p" + cur.lines.indexOf(l) };
    const d = l.at ? day(l.at, now) : "Today";
    if (prev && d !== prev) v.day = d;
    prev = d;
    // A status line is plain words, as the prototype's. Ready to merge, the
    // host it ends with is drawn as the link to try it (A22).
    const t = l.who === "status" && l.status ? tryIt(l.status.try) : null, tail = t ? " Try it: " + t.host : "";
    const text = tail && l.text.endsWith(tail) ? l.text.slice(0, -tail.length) : l.text;
    if (text !== l.text) v.try = t;
    if (l.who === "note") v.html = render(l.text, R).replace(/^<p>|<\/p>$/g, "");
    else v.html = render(text, l.who === "status" ? {} : { ...R, cmd: l.who === "person" });
    v.text = l.text;
    if (l.files && l.files.length) v.files = l.files.map((f) => ({ name: f.name, size: f.size, kind: f.kind }));
    if (l.queued) v.queued = l.queued;
    if (l.adds) v.adds = l.adds;
    if (l.status) v.status = { cls: "obeya-s-" + l.status.to, from: CHANGE[l.status.from] || l.status.from, to: CHANGE[l.status.to] || l.status.to };
    const ch = l.choices, failed = !!l.failed;
    if (failed) v.failed = true;
    // A press goes to industry, so none is offered while the factory cannot
    // be read; trying a failed turn again asks only the helper.
    const off = !!(ch && ch.offer) && !failed && !s.readable;
    if (ch && ch.items && ch.items.length) {
      v.choices = { offer: !!ch.offer, chosen: ch.chosen, items: ch.items.map((/** @type {any} */ it) => ({ id: it.id, label: it.label, enabled: it.enabled !== false && !ch.chosen && !!c && !off, why: off ? DOWN : it.why || null, busy: !!s.busy["choose:" + l.seq + ":" + it.id] })) };
    } else if (l.press && !ch) v.press = { label: l.press.label, busy: !!s.busy["press:" + l.seq], off: !s.readable };
    if (l.draft && l.seq === lastDraft && c && c.draft === "open" && !l.draft.filed) {
      const dr = l.draft, on = dr.split ? dr.subs.filter((/** @type {any} */ x) => x.on).length : 0;
      v.draft = { bug: dr.kind === "problem", title: dr.title, html: render(dr.body || "", R), epic: dr.epic, split: dr.split, subs: dr.subs.map((/** @type {any} */ x) => ({ title: x.title, on: x.on })),
        file: fileLabel(dr.epic, on), login: s.login, busy: !!s.busy["file:" + c.cid], keeping: !!s.busy["keep:" + c.cid], can: s.canFile && s.readable, down: !s.readable };
    }
    return v;
  });
  return m;
}
