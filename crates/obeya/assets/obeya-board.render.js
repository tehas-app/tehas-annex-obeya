// Draws the board. A drag, an arrow or a release picker asks industry to
// move a ticket or its epic; the board is drawn from its answer.
import { button, busy, el, epicId, icon, mini, skeleton, ICON } from "./obeya-kit.js";
import { foot, head } from "./obeya-sheet.js";

const WAND = '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3 13 10 6M9 3.5V2M12.5 7H14M11.5 4.5l1-1M5.5 2.5l.5 1.5 1.5.5-1.5.5-.5 1.5L5 5l-1.5-.5L5 4z" stroke="currentColor" stroke-width="1.4" fill="none" stroke-linecap="round" stroke-linejoin="round"/></svg>';

/** @param {HTMLElement} host @param {import("./obeya-kit.js").Ctx} ctx */
export function mount(host, { emit }) {
  const close = () => emit("close");
  /** @type {{ key: string, pin: any, slot: string, at: number } | null} */
  let drag = null;
  const clear = () => { for (const x of host.querySelectorAll(".obeya-drop-before, .obeya-drop-end")) x.classList.remove("obeya-drop-before", "obeya-drop-end"); };
  /** @param {any} m @param {any} col @param {any} u @param {number} ui @param {any} t */
  function card(m, col, u, ui, t) {
    const done = !u, title = button("obeya-bc-title", null, () => emit("open-ticket", { n: t.n }));
    const li = el("li", "obeya-board-card " + (done ? "obeya-done" : "obeya-s-" + t.stage + (t.stage === "review" ? " obeya-almost" : "") + (u.frozen ? " obeya-frozen-card" : "") + (t.from ? " obeya-moved" : "")));
    title.append(el("span", "obeya-id", "#" + t.n), el("span", "obeya-t", t.title));
    if (done) {
      const main = el("div", "obeya-bc-main"), meta = el("div", "obeya-bc-meta");
      meta.append(el("span", "obeya-bc-state", "\u2713 Finished"));
      main.append(title, meta);
      li.append(el("span", "obeya-bc-rank", "\u2713"), main);
      return li;
    }
    li.dataset.obeyaN = String(t.n);
    li.draggable = !m.preview && !u.frozen;
    li.addEventListener("dragstart", (e) => { drag = { key: u.key, pin: u.pin, slot: col.slot, at: ui }; li.classList.add("obeya-dragging"); if (e.dataTransfer) { e.dataTransfer.effectAllowed = "move"; e.dataTransfer.setData("text/plain", "#" + t.n); } });
    li.addEventListener("dragend", () => { drag = null; li.classList.remove("obeya-dragging"); clear(); });
    const main = el("div", "obeya-bc-main"), meta = el("div", "obeya-bc-meta");
    meta.append(el("span", "obeya-bc-state", t.stage === "review" ? "✓ Ready to merge" : t.words));
    if (t.urgent) meta.append(el("span", "obeya-bc-urgent", "Urgent"));
    if (t.frozen) meta.append(icon(el("span", "obeya-bc-frozen", "Frozen while " + (t.stage === "plan" ? "planned" : "built")), ICON.snow));
    if (u.pinned && !u.epic) meta.append(el("span", "obeya-bc-from", "Pinned to the front"));
    if (t.from) meta.append(el("span", "obeya-bc-from", "from " + t.from));
    main.append(title, meta);
    const ctl = el("div", "obeya-bc-ctl"), who = u.epic ? "epic #" + u.epic : "#" + t.n;
    const up = button("obeya-bc-btn", "↑", () => emit("move", { pin: u.pin, to: col.slot, at: ui - 1 })), down = button("obeya-bc-btn", "↓", () => emit("move", { pin: u.pin, to: col.slot, at: ui + 1 }));
    up.disabled = ui === 0;
    down.disabled = ui === col.units.length - 1;
    up.setAttribute("aria-label", "Move " + who + " up");
    down.setAttribute("aria-label", "Move " + who + " down");
    const sel = el("select", "obeya-bc-rel");
    sel.setAttribute("aria-label", "Release of #" + t.n);
    for (const r of m.releases) { const o = el("option", null, r.label); o.value = r.slot; o.selected = r.slot === col.slot; sel.append(o); }
    sel.addEventListener("change", () => emit("move", { pin: u.pin, to: sel.value, at: -1 }));
    ctl.append(up, down, sel);
    ctl.hidden = m.preview || u.frozen;
    li.append(el("span", "obeya-bc-rank", String(t.rank)), main, ctl);
    return li;
  }
  return {
    /** @param {any} m */
    update(m) {
      if (!m.open) return host.replaceChildren();
      const keep = [...host.querySelectorAll(".obeya-board-list")].map((x) => x.scrollTop);
      const body = el("div", "obeya-sheet-body obeya-board-body"), cols = el("div", "obeya-board-cols" + (m.preview ? " obeya-previewing" : ""));
      if (!m.cols) {
        if (m.error) body.append(el("p", "obeya-no-comments", m.error));
        else for (let i = 0; i < 3; i++) { const c = el("div", "obeya-board-col"); c.append(skeleton(7, "obeya-tall")); cols.append(c); }
        body.append(cols);
        return host.replaceChildren(head("Milestones", m.error ? null : "Reading the releases…", close), body);
      }
      const auto = icon(button("obeya-btn obeya-auto", m.planning ? "Planning…" : "Auto release", () => { busy(auto, true); emit("propose"); }), WAND);
      auto.title = "Propose a plan: urgent tickets next, the rest balanced across the releases in waves";
      auto.disabled = m.preview;
      if (m.planning) busy(auto, true);
      if (m.preview) {
        const b = el("div", "obeya-plan-banner"), p = el("p");
        p.append(el("b", null, m.moved ? "Auto release proposes " + m.moved + " moves." : "Everything is already in place."),
          m.moved ? " " + (m.urgent ? m.urgent + " urgent ticket" + (m.urgent === 1 ? " goes" : "s go") + " next; the" : " The") + " rest are balanced across the releases in waves. Work under way stays put. Nothing is saved until you apply." : " Nothing would move.");
        const apply = button("obeya-btn obeya-primary", m.applying ? "Applying…" : "Apply plan", () => { busy(apply, true); emit("apply"); });
        apply.disabled = !m.moved;
        if (m.applying) busy(apply, true);
        b.append(p, button("obeya-btn", "Cancel", () => emit("cancel")), apply);
        body.append(b);
      }
      for (const col of m.cols) {
        const sec = el("section", "obeya-board-col"), top = el("div", "obeya-ms-top"), list = el("ol", "obeya-board-list"), bar = mini(col.segs);
        sec.setAttribute("aria-label", col.title);
        top.append(el("h3", null, col.title), el("span", "obeya-ms-when", col.slot), el("span", "obeya-ms-count", col.open + " open"));
        bar.classList.add("obeya-big", "obeya-ms-bar");
        col.units.forEach((/** @type {any} */ u, /** @type {number} */ ui) => {
          const cards = u.cards.map((/** @type {any} */ t) => card(m, col, u, ui, t));
          if (!u.epic) return list.append(...cards);
          const g = el("li", "obeya-board-group"), gh = el("div", "obeya-bg-head"), inner = el("ol", "obeya-bg-list");
          gh.append(epicId(u.epic), el("b", null, u.title), el("span", null, "ships as one" + (u.pinned ? " · Pinned to the front" : "") + (u.fin ? " · " + u.fin + " of " + u.all + " finished" : "")));
          inner.append(...cards);
          g.append(gh, inner);
          list.append(g);
        });
        if (!col.units.length) list.append(el("li", "obeya-board-empty", "Drop a ticket here"));
        const spots = () => /** @type {HTMLElement[]} */ ([...list.children].filter((c) => c.matches(".obeya-board-group, .obeya-board-card:not(.obeya-done)")));
        list.addEventListener("dragover", (e) => {
          if (!drag) return;
          e.preventDefault();
          const all = spots(), i = all.findIndex((c) => e.clientY < c.getBoundingClientRect().top + c.offsetHeight / 2);
          clear();
          if (i < 0) list.classList.add("obeya-drop-end"); else all[i].classList.add("obeya-drop-before");
          list.dataset.obeyaBefore = String(i < 0 ? col.units.length : col.units.findIndex((/** @type {any} */ u) => u.cards.some((/** @type {any} */ t) => String(t.n) === (all[i].dataset.obeyaN || (/** @type {HTMLElement} */ (all[i].querySelector(".obeya-board-card")) || all[i]).dataset.obeyaN))));
        });
        list.addEventListener("dragleave", (e) => { if (!list.contains(/** @type {Node} */ (e.relatedTarget))) list.classList.remove("obeya-drop-end"); });
        list.addEventListener("drop", (e) => {
          e.preventDefault();
          if (!drag) return;
          let at = +(list.dataset.obeyaBefore || 0);
          if (drag.slot === col.slot && drag.at < at) at--;
          const d = drag;
          drag = null;
          clear();
          if (!(d.slot === col.slot && d.at === at)) emit("move", { pin: d.pin, to: col.slot, at });
        });
        if (col.done.length) {
          list.append(el("li", "obeya-board-sep", "Finished · " + col.done.length));
          for (const t of col.done) list.append(card(m, col, null, 0, t));
        }
        sec.append(top, bar, list);
        cols.append(sec);
      }
      body.append(cols);
      const save = el("span", "obeya-off obeya-save-state" + (m.save === "saving" ? " obeya-saving" : ""), m.save === "saving" ? "Saving…" : m.save === "saved" ? "✓ All changes saved" : "Changes are saved as you make them.");
      save.id = "obeya-board-save";
      host.replaceChildren(head("Milestones", (m.live ? "Live now: " + m.live + ". " : "") + "Drag tickets to set their order: it is the order the factory works in. An epic moves and ships as one. New tickets join the backlog, " + m.backlog + ", at the end.", close, [auto]),
        body, foot(save, button("obeya-btn", "Done", close)));
      host.querySelectorAll(".obeya-board-list").forEach((x, i) => { x.scrollTop = keep[i] || 0; });
    },
  };
}
