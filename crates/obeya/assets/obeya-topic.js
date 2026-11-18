// The chat's header: what it is about, which opens the whole ticket, the
// helper's name and the chat's id to copy, and the chat's own presses.
import { button, busy, copy, el, epicId, icon, ICON } from "./obeya-kit.js";

/**
 * @param {HTMLElement} topic the header to draw in @param {any} m the chat's model
 * @param {(verb: string, detail?: any) => void} emit
 */
export function topic(topic, m, emit) {
  topic.replaceChildren();
  const t = m.topic;
  if (!t) {
    const w = el("div", "obeya-topic-what");
    w.append(el("span", "obeya-tag obeya-k-wizard", "New"), el("b", null, m.mode === "missing" ? "This chat is not here" : "New chat"));
    topic.append(w);
    return;
  }
  const what = t.open ? button("obeya-topic-open", null, () => emit("view-ticket")) : el("div", "obeya-topic-what");
  if (t.kind === "wizard") what.append(el("span", "obeya-tag obeya-k-wizard", "New"), el("b", null, t.title), el("small", null, t.when));
  else what.append(el("span", "obeya-tag obeya-k-" + t.kind, t.kind === "epic" ? "Epic" : "Ticket"), t.kind === "epic" ? epicId(t.n, "obeya-num") : el("span", "obeya-num", "#" + t.n), el("b", null, t.title));
  if (t.open) { what.title = "Open the whole ticket"; what.append(el("span", "obeya-view", t.label)); }
  const who = button("obeya-chat-who", null, async () => {
    const ref = t.helper + "#" + t.cid;
    emit("copied", { ref, ok: await copy(ref) });
  });
  who.title = "Copy this chat's id, to mention it in another chat";
  who.append(el("span", "obeya-cw-bot", t.helper), el("span", "obeya-cw-id", "#" + t.cid));
  topic.append(what, who);
  if (t.own) {
    const pin = icon(button("obeya-act" + (t.pinned ? " obeya-on" : ""), null, () => emit("pin", { cid: t.cid, on: !t.pinned })), ICON.pin);
    pin.append(el("span", "obeya-al", t.pinned ? "Unpin" : "Pin to top"));
    pin.setAttribute("aria-label", t.pinned ? "Unpin" : "Pin to top");
    pin.setAttribute("aria-pressed", String(t.pinned));
    if (t.busyPin) busy(pin, true);
    const x = icon(button("obeya-act obeya-danger", null, () => emit("remove", { cid: t.cid })), ICON.bin);
    x.append(el("span", "obeya-al", "Remove chat"));
    x.setAttribute("aria-label", "Remove chat");
    topic.append(pin, x);
  }
}
