// A ticket's stages, as the chat and the ticket view draw them
// (obeya-parts.render.js). Pure.

const KEYS = ["proto", "line", "plan", "prod", "review", "ship"];
const NAMES = ["Prototype", "In line", "Blueprint", "Production", "Review", "Shipped"];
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
