// A ticket's stages in a line, and the band a frozen ticket shows: drawn
// the same in the chat and in the ticket view.
import { el, icon, ICON } from "./obeya-kit.js";

const KEYS = ["proto", "line", "plan", "prod", "review", "ship"];
const NAMES = ["Prototype", "In line", "Planning", "Production", "Review", "Shipped"];
/** @type {Record<string, string[]>} */
const MARKS = { queue: ["skip", "now"], plan: ["skip", "done", "now"], build: ["skip", "done", "done", "now"], review: ["skip", "done", "done", "done", "wait"], stop: ["skip", "done", "done", "stop"], ship: ["skip", "done", "done", "done", "done", "done"] };

/**
 * The ticket's stages, from its view's progress, else from its stage.
 * @param {any} view @param {string} stage @returns {{ key: string, name: string, mark: string, small: string }[]}
 */
export function stages(view, stage) {
  const p = view && view.progress;
  if (p && Array.isArray(p.stages)) {
    const at = p.detail ? p.detail.at : null;
    return p.stages.map((/** @type {any} */ x, /** @type {number} */ i) => ({ key: x.key, name: x.mark === "stop" ? x.name + ", paused" : x.name, mark: x.mark, small: i === at && x.fact ? x.fact.text : "" }));
  }
  const marks = MARKS[stage] || [];
  return KEYS.map((key, i) => ({ key, name: marks[i] === "stop" ? NAMES[i] + ", paused" : NAMES[i], mark: marks[i] || "todo", small: "" }));
}

/** @param {{ key: string, name: string, mark: string, small: string }[]} stages */
export function line(stages) {
  const ln = el("div", "obeya-line");
  for (const x of stages) {
    const sn = el("div", "obeya-sn obeya-" + x.key + " obeya-" + x.mark);
    sn.append(el("span", "obeya-ring", x.mark === "done" ? "\u2713" : x.mark === "stop" ? "!" : ""), el("b", null, x.name), el("small", null, x.small || "\u00a0"));
    ln.append(sn);
  }
  return ln;
}

/** @param {number} n @param {string} word "planned" or "built" @param {string} where where comments can be left */
export function frozen(n, word, where) {
  const fz = icon(el("div", "obeya-frozen"), ICON.snow), tx = el("p");
  tx.append(el("b", null, "#" + n + " is frozen while it is being " + word + "."), " Comments can be left " + where + " and are answered when the work is done. Work in progress is never pulled from the production line.");
  fz.append(tx);
  return fz;
}

/** One part of a progress row, as industry's progress gives it. @param {any} p */
function part(p) {
  const s = el("span");
  if (p.kind === "what") s.append(el("span", "obeya-what", p.text));
  else if (p.kind === "value") s.append(p.pre || "", el("b", null, String(p.value)), p.post || "");
  else if (p.kind === "link") { const a = el("a", null, p.text); a.href = p.href; a.target = "_blank"; a.rel = "noopener noreferrer"; s.append(p.pre || "", a, p.post || ""); }
  else if (p.kind === "issues") s.append(p.pre || "", (p.issues || []).map((/** @type {number} */ n) => "#" + n).join(", ") + (p.more ? " and " + p.more + " more" : ""));
  else if (p.kind === "tokens") s.append(el("b", null, String(p.count)), " tokens");
  else if (p.kind === "round") s.append("round ", el("b", null, p.at + " of " + p.limit));
  else if (p.kind === "took") s.append(p.pre || "", el("b", null, Math.max(1, Math.round(p.seconds / 60)) + " min"));
  else s.append((p.pre || "") + (p.text || ""));
  return s;
}

/** The box under the stages: what is happening now, in industry's parts. @param {{ tone: string, rows: any[][], ticks: { at: number, total: number } | null }} d */
export function detail(d) {
  const box = el("div", "obeya-detail obeya-" + d.tone);
  for (const row of d.rows) { const dl = el("div", "obeya-dl"); dl.append(...row.map(part)); box.append(dl); }
  if (d.ticks) {
    const tk = el("div", "obeya-ticks");
    for (let i = 1; i <= d.ticks.total; i++) tk.append(el("i", i < d.ticks.at ? "obeya-d" : i === d.ticks.at ? "obeya-n" : ""));
    box.append(tk);
  }
  return box;
}
