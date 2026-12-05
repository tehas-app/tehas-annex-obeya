// The anchored band's model. Pure.
import { STAGES, stageKey } from "./obeya-stage-words.js";
import { segs } from "./obeya-text.js";
import { inRelease } from "./obeya-mega.model.js";

/** @param {import("./obeya-store.js").State} s */
export function model(s) {
  const ts = s.tickets || [], a = s.anchors;
  return {
    down: !s.readable && (a.tasks || a.milestones),
    tasks: a.tasks ? STAGES.concat([["other", "Other"]]).map(([k, name]) => ({ k, name, n: ts.filter((t) => stageKey(t) === k).length })).filter((t) => t.k !== "other" || t.n) : null,
    releases: a.milestones ? (s.releases?.places || []).map((x) => {
      const here = inRelease(s, x), sg = segs(here);
      return { slot: x.slot, title: x.title || "", segs: sg.map(([c, n]) => [c, n]), says: sg.map(([, n, w]) => n + " " + w).join(", "), done: sg[0][1], total: here.length };
    }) : null,
  };
}
