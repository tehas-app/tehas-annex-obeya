// The greeting of a new chat: the person by login, what needs them, and
// three ways to start.
import { button, el, face, icon, ICON } from "./obeya-kit.js";

const STARTS = [["obeya-s-plan", '<svg viewBox="0 0 20 20" aria-hidden="true"><path d="M10 4v12M4 10h12" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"/></svg>', "Start a new ticket", "Describe an idea or a problem; it is written up with you."],
  ["obeya-s-stop", ICON.bell, "What needs me?", "Decisions and approvals waiting for you."],
  ["obeya-s-build", '<svg viewBox="0 0 20 20" aria-hidden="true"><path d="M5 17V3.5M5 4h9l-2 3.5 2 3.5H5" stroke="currentColor" stroke-width="1.8" fill="none" stroke-linejoin="round" stroke-linecap="round"/></svg>', "", "How far the next release has come."]];

/** @param {any} h @param {(verb: string, detail?: any) => void} emit */
export function hello(h, emit) {
  const box = el("div", "obeya-hello"), h1 = el("h1", null, h.greet + ", "), starts = el("div", "obeya-starts");
  h1.append(el("span", "obeya-mention", "@" + h.login), el("span", "obeya-period", "."));
  for (const [cls, ic, title, sub] of STARTS) {
    const t = title || h.release, b = icon(el("span", "obeya-ic"), ic);
    const s = button("obeya-start " + cls, null, () => emit("start", { text: t }));
    s.append(b, el("b", null, t), el("small", null, sub));
    starts.append(s);
  }
  box.append(face("obeya-hello-face"), h1, el("p", null, h.says), starts);
  return box;
}
