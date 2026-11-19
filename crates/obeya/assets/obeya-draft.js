// The draft card, as the chat draws it under the helper's line.
import { button, busy, css, el, md } from "./obeya-kit.js";
import { DOWN } from "./obeya-text.js";

/**
 * The wizard's ticket before it is filed: its text, its split into
 * sub-tickets, and the presses that file it, keep it or change it.
 * @param {number} seq @param {any} d @param {(verb: string, detail?: any) => void} emit
 */
export function draft(seq, d, emit) {
  css("obeya-draft");
  const card = el("div", "obeya-draft"), head = el("div", "obeya-draft-head"), left = el("span");
  left.append(el("span", "obeya-tag " + (d.bug ? "obeya-s-stop" : "obeya-s-plan"), d.bug ? "Problem" : "Idea"), d.epic ? "  part of #" + d.epic : "");
  head.append(left, el("span", null, "Asked by @" + d.login + " · not filed yet"));
  const body = el("div", "obeya-draft-body");
  body.append(el("h3", null, d.title), md(d.html, "obeya-md"));
  card.append(head, body);
  if (d.subs.length) {
    const sp = el("div", "obeya-split"), h = el("div", "obeya-split-head"), on = d.subs.filter((/** @type {any} */ x) => x.on).length;
    h.append(el("b", null, d.split ? "Split into " + on + " sub-ticket" + (on === 1 ? "" : "s") : "Kept as one ticket"),
      button("obeya-link", d.split ? "Keep it as one ticket" : "Split it again", () => emit("draft", { seq: seq, split: !d.split, subs: d.subs.map((/** @type {any} */ x) => x.on) })));
    sp.append(h);
    if (d.split) {
      const ol = el("ol", "obeya-subs");
      sp.append(el("p", "obeya-split-why", "Each one is small enough to build and review on its own. They are filed under " + (d.epic ? "epic #" + d.epic : "this ticket") + ", in this order."), ol);
      d.subs.forEach((/** @type {any} */ x, /** @type {number} */ i) => {
        const li = el("li"), lab = el("label"), cb = el("input");
        cb.type = "checkbox";
        cb.checked = x.on;
        cb.addEventListener("change", () => emit("draft", { seq: seq, split: true, subs: d.subs.map((/** @type {any} */ y, /** @type {number} */ k) => (k === i ? cb.checked : y.on)) }));
        lab.append(cb, el("span", "obeya-sub-n", String(i + 1)), el("span", x.on ? "" : "obeya-off", x.title));
        li.append(lab);
        ol.append(li);
      });
    }
    card.append(sp);
  }
  const foot = el("div", "obeya-draft-foot");
  const file = button("obeya-btn obeya-primary", d.busy ? "Filing…" : d.file, () => { busy(file, true); file.textContent = "Filing…"; emit("file", { seq: seq }); });
  if (d.busy) busy(file, true);
  if (!d.can) { file.disabled = true; file.title = d.down ? DOWN : "You cannot file tickets in this factory."; }
  const keep = button("obeya-btn", "Keep as draft", () => { busy(keep, true); emit("keep", { seq: seq }); });
  if (d.keeping) busy(keep, true);
  foot.append(file, button("obeya-btn", "Change it", () => emit("change")), keep);
  card.append(foot);
  return card;
}
