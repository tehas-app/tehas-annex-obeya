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

/** @param {number} n @param {string} word "planned", "built" or "epic" @param {string} where where comments can be left */
export function frozen(n, word, where) {
  const fz = icon(el("div", "obeya-frozen"), ICON.snow), tx = el("p");
  tx.append(el("b", null, "#" + n + " is frozen while " + (word === "epic" ? "its epic is being worked on." : "it is being " + word + ".")), " Comments can be left " + where + " and are answered when the work is done. Work in progress is never pulled from the production line.");
  fz.append(tx);
  return fz;
}
