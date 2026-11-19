// The anchored band's model. Pure.
import { STAGES, segs } from "./obeya-text.js";
import { inRelease } from "./obeya-mega.model.js";

/** @param {import("./obeya-store.js").State} s */
export function model(s) {
  const ts = s.tickets || [], a = s.anchors;
  return {
    down: !s.readable && (a.tasks || a.milestones),
    tasks: a.tasks ? STAGES.map(([k, name]) => ({ k, name, n: ts.filter((t) => t.stage === k).length })) : null,
    releases: a.milestones ? ((s.releases || {}).slots || []).map((/** @type {any} */ x) => {
      const here = inRelease(s, x), sg = segs(here);
      return { slot: x.slot, title: x.title || "", segs: sg.map(([c, n]) => [c, n]), says: sg.map(([, n, w]) => n + " " + w).join(", "), done: sg[0][1], total: here.length };
    }) : null,
  };
}
