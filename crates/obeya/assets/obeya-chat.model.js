// The chat's model: its header, the ticket's progress and each line as it
// is drawn, Markdown already rendered (escaped) by the one renderer. Pure.
import { render } from "./obeya-markdown.js";
import { CHANGE, DOWN, closeReasons, closedOf, closedStages, fileLabel, minor, ms, planOf, shapedWith, tryIt } from "./obeya-text.js";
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
  const cur = s.cur, c = cur.chat, n = cur.n || (c && c.kind !== "wizard" ? c.ticket : null), tk = ticketOf(s, n);
  if (!n || !c || c.kind !== "ticket") return null;
  const own = v && v.issue === n ? v : null;
  // A closed ticket (D15) has left the open list; its stages show with none
  // current, from its view, read or being read.
  const closed = closedOf(own || (s.view && s.view.issue === n ? s.view : null));
  if (closed) return { n, stages: closedStages(stages(own, (tk && tk.stage) || "queue")), frozen: null, ask: null };
  if (!tk) return null;
  const k = own && own.millwright && own.millwright.ask;
  return { n: tk.n, stages: stages(own, tk.stage), frozen: tk.frozen ? (tk.stage === "plan" ? "planned" : tk.stage === "build" ? "built" : "epic") : null,
    // Options only where the comment would count (B10).
    ask: k ? { question: k.question, options: (k.answers ? k.options || [] : []).map((/** @type {string} */ o) => ({ text: o, busy: !!s.busy["answer:" + tk.n], off: !s.readable })) } : null };
}

/** @type {Record<string, string>} */
const PRESS = { retry: "Try again", start: "Approve", top: "Move to the front", hold: "Hold", release: "Lift the hold", plan: "Ask for a blueprint", refine: "Refine", close: "Close ticket" };
/** The presses the frozen rule rules out (A13, D5): a hold and its lifting. Moves stay the person's; the others are industry's call alone, by its own enabled flag. */
const FROZEN = ["hold", "release"];

/**
 * The presses of what the chat is about, drawn under the box. For a filed
 * ticket: industry's, its place on Milestones and its release, from
 * industry's view of it (`s.view`) once that is read. For an epic: its
 * own, from the releases. None for a draft or a factory that cannot be
 * read. The frozen band is never among the presses (D5): it is a note over
 * the stream in a ticket's chat, and over the presses in the ticket view.
 * @param {import("./obeya-store.js").State} s
 */
export function presses(s) {
  const c = s.cur.chat, n = c ? (c.kind === "wizard" ? c.filed : c.ticket) : s.cur.n;
  if (!n || !s.readable) return null;
  const t = ticketOf(s, n), v = s.view && s.view.issue === n ? s.view : null;
  if ((t && t.isEpic) || (c && (c.kind === "epic" || c.joined))) return epicPresses(s, n);
  if (!v) return null;
  const stage = v.stage || (t && t.stage) || "queue", frozen = !!(v.frozen || (t && t.frozen));
  const link = ((v.progress && v.progress.detail && v.progress.detail.rows) || []).flat().find((/** @type {any} */ p) => p.kind === "link");
  return {
    n, frozen: frozen ? (stage === "plan" ? "planned" : stage === "build" ? "built" : "epic") : null,
    actions: (v.actions || []).filter((/** @type {any} */ a) => PRESS[a.kind] && (a.kind !== "close" || closeReasons(a))).map((/** @type {any} */ a) => ({ kind: a.kind, label: PRESS[a.kind], primary: a.kind === "retry" || a.kind === "start", enabled: a.enabled !== false && !(frozen && FROZEN.includes(a.kind)), why: a.why || null, busy: !!s.busy["act:" + n + ":" + a.kind], reasons: a.kind === "close" ? closeReasons(a) : null })),
    question: v.question && v.question.choices ? v.question.choices.map((/** @type {string} */ q) => ({ label: q, busy: !!s.busy["act:" + n + ":answer:" + q], why: v.question.why || null })) : null,
    pr: stage === "review" && link ? link.href : null,
    tryIt: stage === "review" ? tryIt(v.tryIt || (t && t.tryIt)) : null,
    release: stage !== "ship" && t && t.release ? t.release : null,
    // A ticket in a release can be found on the board; one in an epic ships
    // with its epic, so it has no release of its own to choose.
    inRelease: !!(t && t.release),
    ships: t && t.epic && t.release ? { epic: t.epic, in: minor((((s.releases || {}).slots || []).find((/** @type {any} */ x) => x.slot === t.release) || {}).title || t.release) } : null,
    releases: releaseChoices(s), moving: !!s.busy["move:" + n],
  };
}

/** The releases a ticket or an epic can be moved to. @param {import("./obeya-store.js").State} s */
const releaseChoices = (s) => ((s.releases || {}).slots || []).filter((/** @type {any} */ x) => x.title).map((/** @type {any} */ x) => ({ slot: x.slot, label: minor(x.title) + " (" + x.slot + ")" }));

/**
 * An epic's own presses, as its head on Milestones has them: its release,
 * the front of that release, and Prioritize; and Ask for a blueprint, for each
 * of its tickets not started (D9). An epic being worked on moves where it
 * is. Its release is never current, which takes patches only, unless it
 * is there already (D8). None for an epic in no release.
 * @param {import("./obeya-store.js").State} s @param {number} n
 */
function epicPresses(s, n) {
  /** @type {any[]} */
  const slots = (s.releases || {}).slots || [];
  const col = slots.find((x) => (x.units || []).some((/** @type {any} */ u) => u.pin && u.pin.epic === n));
  if (!col) return null;
  const ui = col.units.findIndex((/** @type {any} */ u) => u.pin && u.pin.epic === n), u = col.units[ui], t = ticketOf(s, n);
  // Close, from industry's view of the epic once it is read (D15).
  const v = s.view && s.view.issue === n ? s.view : null, a = v && (v.actions || []).find((/** @type {any} */ x) => x.kind === "close"), reasons = closeReasons(a);
  return { n, epic: true, frozen: !!u.frozen, release: col.slot, front: ui > 0 ? 0 : null,
    close: reasons ? { kind: "close", label: "Close epic", enabled: a.enabled !== false, why: a.why || null, busy: !!s.busy["act:" + n + ":close"], reasons } : null,
    plan: t ? { ...planOf(t, (k) => ticketOf(s, k)), busy: !!s.busy["epicplan:" + n] } : null,
    releases: releaseChoices(s).filter((/** @type {any} */ r) => r.slot !== "current" || col.slot === "current"), moving: !!s.busy["move:" + n] };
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
    // A turn a plugin shaped: its proposals say so, and its links are text (D14).
    const shaped = shapedWith(l.shaped), RL = shaped ? { ...R, links: false } : R;
    if (l.who === "note") v.html = render(l.text, R).replace(/^<p>|<\/p>$/g, "");
    else v.html = render(text, l.who === "status" ? {} : { ...RL, cmd: l.who === "person" });
    v.text = l.text;
    if (l.files && l.files.length) v.files = l.files.map((f) => ({ name: f.name, size: f.size, kind: f.kind }));
    if (l.queued) v.queued = l.queued;
    if (l.adds) v.adds = { n: l.adds.n, point: l.adds.point, shaped };
    // A change shown first: its presses go once it is made, replaced or stale.
    if (l.edit) v.edit = { n: l.edit.n, titleWas: l.edit.titleWas, title: l.edit.title, was: l.edit.was, body: l.edit.body, state: l.edit.state, shaped };
    const shut = !!l.edit && l.edit.state !== "open";
    if (l.status) v.status = { cls: "obeya-s-" + l.status.to, from: CHANGE[l.status.from] || l.status.from, to: CHANGE[l.status.to] || l.status.to };
    const ch = l.choices, failed = !!l.failed;
    if (failed) v.failed = true;
    // A press goes to industry, so none is offered while the factory cannot
    // be read; trying a failed turn again asks only the helper.
    const off = !!(ch && ch.offer) && !failed && !s.readable;
    if (ch && ch.items && ch.items.length && !shut) {
      v.choices = { offer: !!ch.offer, chosen: ch.chosen, items: ch.items.map((/** @type {any} */ it) => ({ id: it.id, label: it.label, enabled: it.enabled !== false && !ch.chosen && !!c && !off, why: off ? DOWN : it.why || null, busy: !!s.busy["choose:" + l.seq + ":" + it.id] })) };
    } else if (l.press && !ch) v.press = { label: l.press.label, busy: !!s.busy["press:" + l.seq], off: !s.readable };
    if (l.draft && l.seq === lastDraft && c && c.draft === "open" && !l.draft.filed) {
      const dr = l.draft, on = dr.split ? dr.subs.filter((/** @type {any} */ x) => x.on).length : 0, by = shapedWith(dr.shaped && dr.shaped.labels), DR = by ? { ...R, links: false } : R;
      v.draft = { bug: dr.kind === "problem", title: dr.title, html: render(dr.body || "", DR), epic: dr.epic, split: dr.split, subs: dr.subs.map((/** @type {any} */ x) => ({ title: x.title, on: x.on, html: x.body ? render(x.body, DR) : "" })), shaped: by,
        file: fileLabel(dr.epic, on), login: s.login, busy: !!s.busy["file:" + c.cid], keeping: !!s.busy["keep:" + c.cid], can: s.canFile && s.readable, down: !s.readable };
    }
    return v;
  });
  return m;
}
