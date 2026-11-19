// Draws the side: Needs you, then the chats or the recent tickets.
import { button, el, epicId, icon, inner, ICON } from "./obeya-kit.js";
import { DOWN } from "./obeya-text.js";

/** @param {HTMLElement} host @param {import("./obeya-kit.js").Ctx} ctx */
export function mount(host, { emit }) {
  /** @param {string} id */
  const $ = (id) => /** @type {HTMLElement} */ (host.querySelector("#" + id));
  const attn = $("obeya-attn"), chats = $("obeya-chats"), recent = $("obeya-epics"), count = $("obeya-attn-n");
  $("obeya-newchat").addEventListener("click", () => emit("new-chat"));
  const tabs = /** @type {HTMLElement[]} */ ([...host.querySelectorAll(".obeya-seg button")]);
  for (const b of tabs) b.addEventListener("click", () => emit("tab", { tab: b.dataset.obeyaPane === "obeya-epics" ? "tickets" : "chats" }));
  /** @param {HTMLElement} into @param {number} n @param {string} kind */
  const all = (into, n, kind) => { if (n > 7) into.append(button("obeya-all", "View all " + n, () => emit("list", { kind }))); };
  return {
    /** @param {any} m */
    update(m) {
      count.textContent = String(m.needsN);
      count.dataset.obeyaN = String(m.needsN);
      $("obeya-needs").classList.toggle("obeya-clear", !m.needsN);
      attn.replaceChildren();
      if (!m.needsN) attn.append(el("p", "obeya-empty", "Nothing needs you right now."));
      for (const x of m.needs) {
        if (x.cid) {
          const r = icon(button("obeya-row obeya-remind obeya-k-left obeya-nudge", null, () => emit("open-chat", { cid: x.cid })), ICON.bell);
          const t = el("span", "obeya-t", x.text);
          t.append(el("span", "obeya-sub", x.sub));
          r.append(t);
          attn.append(r);
        } else {
          const r = button("obeya-row obeya-listed obeya-k-" + x.kind, null, () => emit("open-ticket", { n: x.n }));
          r.setAttribute("aria-current", String(x.current));
          r.title = x.text;
          r.append(el("span", "obeya-id", "#" + x.n), el("span", "obeya-t", x.text));
          attn.append(r);
        }
      }
      all(attn, m.needsN, "needs");
      host.dataset.obeyaNudge = String(m.nudge);
      host.dataset.obeyaNeeds = String(m.needsN);
      for (const b of tabs) {
        const on = (b.dataset.obeyaPane === "obeya-epics") === (m.tab === "tickets");
        b.setAttribute("aria-selected", String(on));
      }
      for (const [pane, on] of /** @type {[HTMLElement, boolean][]} */ ([[chats, m.tab !== "tickets"], [recent, m.tab === "tickets"]])) {
        pane.classList.toggle("obeya-off", !on);
        pane.inert = !on;
        if (on) pane.removeAttribute("aria-hidden"); else pane.setAttribute("aria-hidden", "true");
      }
      chats.replaceChildren();
      for (const c of m.chats) {
        const r = button("obeya-row obeya-listed " + c.cls + (c.unread ? " obeya-unread" : ""), null, () => emit("open-chat", { cid: c.cid }));
        r.setAttribute("aria-current", String(c.current));
        r.title = c.busy ? "Working on it" : c.unread ? "New: " + c.unread : c.state;
        r.append(c.n ? (c.epic ? epicId(c.n) : el("span", "obeya-id", "#" + c.n)) : el("span", "obeya-id obeya-chip", c.chip), el("span", "obeya-t", c.title),
          c.busy ? el("span", "obeya-spin") : el("span", "obeya-m", c.m));
        if (c.own) {
          const pn = icon(inner("obeya-pin" + (c.pinned ? " obeya-on" : ""), (c.pinned ? "Unpin " : "Pin ") + c.name, () => emit("pin", { cid: c.cid, on: !c.pinned, from: true })), ICON.pin);
          pn.title = c.pinned ? "Unpin from the top" : "Pin to the top";
          pn.setAttribute("aria-pressed", String(c.pinned));
          const x = inner("obeya-x", "Remove " + c.name, () => emit("remove", { cid: c.cid }));
          x.textContent = "×";
          x.title = "Remove this chat";
          r.append(pn, x);
        }
        chats.append(r);
      }
      all(chats, m.chatsN, "chats");
      recent.replaceChildren();
      if (m.down) return recent.append(el("p", "obeya-empty", DOWN));
      if (!m.recentN) recent.append(el("p", "obeya-empty", "Tickets you open show here, so you can get back to them."));
      for (const t of m.recent) {
        const r = button("obeya-row obeya-listed obeya-s-" + t.stage, null, () => emit("open-ticket", { n: t.n }));
        r.setAttribute("aria-current", String(t.current));
        r.title = t.title + ", " + t.words + ".";
        r.append(el("span", "obeya-id", "#" + t.n), el("span", "obeya-t", t.title), el("span", "obeya-m", t.m));
        recent.append(r);
      }
      all(recent, m.recentN, "recent");
    },
  };
}
