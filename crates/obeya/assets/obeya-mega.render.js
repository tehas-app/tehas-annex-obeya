// Draws a mega menu, in the top layer; placeholders while it is read.
import { button, el, epicId, icon, inner, mini, skeleton } from "./obeya-kit.js";
import { DOWN } from "./obeya-text.js";

export const ANCHOR = '<svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="3.5" r="1.6" stroke="currentColor" stroke-width="1.4" fill="none"/><path d="M8 5.1V14M5 8h6M2.8 10.2c.6 2.2 2.7 3.8 5.2 3.8s4.6-1.6 5.2-3.8" stroke="currentColor" stroke-width="1.4" fill="none" stroke-linecap="round"/></svg>';

/** @param {HTMLElement} host @param {import("./obeya-kit.js").Ctx} ctx */
export function mount(host, ctx) {
  const { emit } = ctx;
  /** @param {string} verb @param {any} [d] */
  const go = (verb, d) => () => { emit("close"); emit(verb, d); };
  /** @param {string} title @param {string} sub @param {HTMLElement[]} acts */
  const head = (title, sub, acts) => {
    const h = el("div", "obeya-mega-head"), t = el("div"), a = el("div", "obeya-mega-actions");
    t.append(el("h2", null, title), el("p", null, sub));
    a.append(...acts);
    h.append(t, a);
    return h;
  };
  /** @param {any} m @param {string} which */
  const anchor = (m, which) => {
    const on = !!m.anchors[which];
    const b = icon(button("obeya-btn obeya-anchor" + (on ? " obeya-on" : ""), null, () => emit("anchor", { which, on: !on })), ANCHOR);
    b.append(on ? "Anchored" : "Anchor under the bar");
    b.setAttribute("aria-pressed", String(on));
    b.title = on ? "Stop keeping it open under the bar" : "Keep it open under the bar, just for you";
    return b;
  };
  /** @param {number} n @param {string} title @param {string} [cls] @param {string} [m] */
  const row = (n, title, cls, m) => {
    const r = button("obeya-mega-row" + (cls ? " " + cls : ""), null, go("open-ticket", { n }));
    r.title = title;
    r.append(el("span", "obeya-id", "#" + n), el("span", "obeya-t", title));
    if (m) r.append(el("span", "obeya-m", m));
    return r;
  };
  return {
    /** @param {any} m */
    update(m) {
      const pop = /** @type {any} */ (host);
      if (!m.which) { host.replaceChildren(); if (pop.hidePopover && host.matches(":popover-open")) pop.hidePopover(); return; }
      if (pop.showPopover && !host.matches(":popover-open")) pop.showPopover();
      host.setAttribute("aria-label", { tasks: "Tasks", milestones: "Milestones", pins: "Pinned chats" }[/** @type {"tasks"} */ (m.which)]);
      const grid = el("div", "obeya-mega-grid obeya-cols-" + ({ tasks: "6", milestones: "3", pins: "cards" }[/** @type {"tasks"} */ (m.which)]));
      if (m.down) return host.replaceChildren(el("p", "obeya-col-none", DOWN));
      if (!m.ready) {
        for (let i = 0; i < (m.which === "tasks" ? 6 : 3); i++) { const c = el("div", "obeya-mega-col"); c.append(skeleton(4)); grid.append(c); }
        host.replaceChildren(skeleton(1, "obeya-head-skel"), grid);
        return;
      }
      if (m.which === "tasks") {
        host.replaceChildren(head("Tasks", m.open + " open tickets" + (m.toward ? ", toward " + m.toward : "") + ". Pick one to talk about it.",
          [anchor(m, "tasks"), button("obeya-btn", "View all tasks", go("list", { kind: "tasks" }))]));
        for (const c of m.cols) {
          const col = el("section", "obeya-mega-col obeya-s-" + c.k), h = el("div", "obeya-col-head");
          h.append(el("span", "obeya-dot"), el("b", null, c.name), el("span", "obeya-col-n", String(c.n)));
          col.append(h, el("p", "obeya-col-about", c.about));
          if (!c.n) col.append(el("p", "obeya-col-none", "Nothing here right now."));
          for (const t of c.rows) col.append(row(t.n, t.title));
          if (c.n > c.rows.length) col.append(button("obeya-col-all", "View all " + c.n, go("list", { kind: "stage", stage: c.k })));
          grid.append(col);
        }
      } else if (m.which === "milestones") {
        host.replaceChildren(head("Milestones", (m.live ? "Live now: " + m.live + ". " : "") + "Below, the releases the factory works toward and the tickets in each.",
          [anchor(m, "milestones"), button("obeya-btn", "Open the Milestones view", go("board")), button("obeya-btn obeya-primary", "View all tickets", go("list", { kind: "release", release: "all" }))]));
        for (const c of m.cols) {
          const col = el("section", "obeya-mega-col obeya-rel-col"), h = el("div", "obeya-col-head"), bar = mini(c.segs);
          h.append(el("b", null, c.title), el("span", "obeya-col-when", c.slot));
          bar.classList.add("obeya-big");
          col.append(h, bar, el("p", "obeya-col-about", c.done + " of " + c.total + " tickets finished"));
          for (const t of c.rows) col.append(row(t.n, t.title, "obeya-s-" + t.stage, t.words));
          if (c.total > c.rows.length) col.append(button("obeya-col-all", "View all " + c.total + " tickets", go("list", { kind: "release", release: c.slot })));
          grid.append(col);
        }
      } else {
        host.replaceChildren(head("Pinned chats", m.cards.length + " of 5 pinned. Pin a chat from its header or its row in the side.", [button("obeya-btn", "View all chats", go("list", { kind: "chats" }))]));
        if (!m.cards.length) { host.append(el("p", "obeya-col-none", "Nothing pinned yet.")); return; }
        for (const c of m.cards) {
          const card = button("obeya-pin-card " + c.cls + (c.unread ? " obeya-unread" : ""), null, go("open-chat", { cid: c.cid }));
          card.setAttribute("aria-current", String(c.current));
          const top = el("div", "obeya-pc-top");
          top.append(c.n ? (c.epic ? epicId(c.n) : el("span", "obeya-id", "#" + c.n)) : el("span", "obeya-id obeya-chip", c.chip), el("span", "obeya-tag " + c.cls, c.kind), el("span", "obeya-pc-when", c.when));
          const x = inner("obeya-unpin", "Unpin " + c.name, () => emit("pin", { cid: c.cid, on: false }));
          x.textContent = "×";
          x.title = "Unpin";
          card.append(top, el("b", "obeya-pc-title", c.title), el("p", "obeya-pc-last", c.state), x);
          grid.append(card);
        }
      }
      host.append(grid);
    },
  };
}
