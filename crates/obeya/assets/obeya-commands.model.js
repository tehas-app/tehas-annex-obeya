// The Commands view's model. Pure.
import { source } from "./obeya-composer.model.js";

/** @param {import("./obeya-store.js").State} s */
export function model(s) {
  if (!s.sheet || s.sheet.kind !== "commands") return { open: false };
  return {
    open: true, saving: !!s.busy["cmd:new"],
    rows: s.commands.map((c) => ({ name: c.name, text: c.text, src: source(c, s.login), other: !c.builtin && !!c.by && c.by !== s.login, own: !c.builtin && (!c.by || c.by === s.login), shared: !!c.shared, busy: !!s.busy["cmd:" + c.name] })),
  };
}
