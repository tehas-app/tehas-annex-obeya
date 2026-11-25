// A ticket's stages, as the chat and the ticket view draw them
// (obeya-parts.render.js). Pure.
import { CHANGE } from "./obeya-text.js";
/** @import { TicketView } from "./obeya-types" */

const KEYS = ["idea", "line", "plan", "prod", "review", "ship"];
const NAMES = "idea queue plan build review ship".split(" ").map((k) => CHANGE[k]);
/** @type {Record<string, string[]>} */
const MARKS = { idea: ["now"], queue: ["done", "now"], plan: ["done", "done", "now"], build: ["done", "done", "done", "now"], review: ["done", "done", "done", "done", "wait"], stop: ["done", "done", "done", "stop"], ship: ["done", "done", "done", "done", "done", "done"] };

/**
 * The ticket's stages, from its view's progress, else from its stage.
 * @param {TicketView | null | undefined} view @param {string} stage @returns {{ key: string, name: string, mark: string, small: string }[]}
 */
export function stages(view, stage) {
  const p = view && view.progress;
  if (p && Array.isArray(p.stages)) {
    const at = p.detail ? p.detail.at : null;
    return p.stages.map((x, i) => ({ key: x.key, name: x.mark === "stop" ? x.name + ", paused" : x.name, mark: x.mark, small: i === at && x.fact ? x.fact.text : "" }));
  }
  const marks = MARKS[stage] || [];
  return KEYS.map((key, i) => ({ key, name: marks[i] === "stop" ? NAMES[i] + ", paused" : NAMES[i], mark: marks[i] || "todo", small: "" }));
}
