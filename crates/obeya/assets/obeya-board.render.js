// Draws the board. A drag, an arrow or a release picker asks industry to
// move a ticket or its epic; the board is drawn from its answer.
import { createEffect, createSignal, html, isPending } from "./kit/vendor/solid.js";
import { releases } from "./obeya-data.render.js";
import { ICON, Mini, epicId, foot, head, icon, press, pressing, skeleton, useModel, viewOn } from "./obeya-parts.render.js";
import { model } from "./obeya-board.model.js";

const WAND = '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3 13 10 6M9 3.5V2M12.5 7H14M11.5 4.5l1-1M5.5 2.5l.5 1.5 1.5.5-1.5.5-.5 1.5L5 5l-1.5-.5L5 4z" stroke="currentColor" stroke-width="1.4" fill="none" stroke-linecap="round" stroke-linejoin="round"/></svg>';

export const mount = viewOn((props, ctx, board) => {
  const { emit } = ctx;
  const m = useModel(model, props);
  const close = () => emit("close");
  /** The card being dragged. @type {[() => { pin: any, slot: string, at: number } | null, (v: any) => any]} */
  const [drag, setDrag] = createSignal(/** @type {{ pin: any, slot: string, at: number } | null} */ (null));
  /** Where each list was scrolled, so a new drawing keeps it. @type {number[]} */
  const scrolled = [];
  const clear = () => { for (const x of board.querySelectorAll(".obeya-drop-before, .obeya-drop-end")) x.classList.remove("obeya-drop-before", "obeya-drop-end"); };
  /** @param {any} x @param {any} col @param {any} u @param {number} ui @param {any} t */
  function card(x, col, u, ui, t) {
    const title = html`<button class="obeya-bc-title" type="button" onClick=${press(() => emit("open-ticket", { n: t.n }))}><span class="obeya-id">${"#" + t.n}</span><span class="obeya-t">${t.title}</span></button>`;
    if (!u) return html`<li class="obeya-board-card obeya-done"><span class="obeya-bc-rank">✓</span><div class="obeya-bc-main">${title}<div class="obeya-bc-meta"><span class="obeya-bc-state">✓ Finished</span></div></div></li>`;
    const who = u.epic ? "epic #" + u.epic : "#" + t.n;
    const cls = "obeya-board-card obeya-s-" + t.stage + (t.stage === "review" ? " obeya-almost" : "") + (u.frozen ? " obeya-frozen-card" : "") + (t.from ? " obeya-moved" : "");
    return html`<li class=${cls} data-obeya-n=${String(t.n)} draggable=${String(!x.preview && !u.frozen)}
      onDragStart=${(/** @type {DragEvent} */ e) => {
        setDrag({ pin: u.pin, slot: col.slot, at: ui });
        /** @type {HTMLElement} */ (e.currentTarget).classList.add("obeya-dragging");
        if (e.dataTransfer) { e.dataTransfer.effectAllowed = "move"; e.dataTransfer.setData("text/plain", "#" + t.n); }
      }}
      onDragEnd=${(/** @type {DragEvent} */ e) => { setDrag(null); /** @type {HTMLElement} */ (e.currentTarget).classList.remove("obeya-dragging"); clear(); }}>
      <span class="obeya-bc-rank">${String(t.rank)}</span><div class="obeya-bc-main">${title}<div class="obeya-bc-meta"><span class="obeya-bc-state">${t.stage === "review" ? "✓ Ready to merge" : t.words}</span>${t.urgent
        ? html`<span class="obeya-bc-urgent">Urgent</span>` : null}${t.frozen ? html`<span class="obeya-bc-frozen">${icon(ICON.snow)}${"Frozen while " + (t.stage === "plan" ? "planned" : "built")}</span>` : null}${u.pinned && !u.epic
        ? html`<span class="obeya-bc-from">Pinned to the front</span>` : null}${t.from ? html`<span class="obeya-bc-from">${"from " + t.from}</span>` : null}</div></div>
      <div class="obeya-bc-ctl" hidden=${x.preview || u.frozen}><button class="obeya-bc-btn" type="button" aria-label=${"Move " + who + " up"} disabled=${ui === 0}
        onClick=${press(() => emit("move", { pin: u.pin, to: col.slot, at: ui - 1 }))}>↑</button><button class="obeya-bc-btn" type="button" aria-label=${"Move " + who + " down"} disabled=${ui === col.units.length - 1}
        onClick=${press(() => emit("move", { pin: u.pin, to: col.slot, at: ui + 1 }))}>↓</button><select class="obeya-bc-rel" aria-label=${"Release of #" + t.n}
        onChange=${(/** @type {Event} */ e) => emit("move", { pin: u.pin, to: /** @type {HTMLSelectElement} */ (e.currentTarget).value, at: -1 })}>${x.releases.map((/** @type {any} */ r) =>
          html`<option value=${r.slot} selected=${r.slot === col.slot}>${r.label}</option>`)}</select></div></li>`;
  }
  /** @param {any} x @param {any} col @param {number} ci */
  function column(x, col, ci) {
    /** @param {HTMLElement} list */
    const spots = (list) => /** @type {HTMLElement[]} */ ([...list.children].filter((c) => c.matches(".obeya-board-group, .obeya-board-card:not(.obeya-done)")));
    /** @param {DragEvent} e */
    const over = (e) => {
      if (!drag()) return;
      e.preventDefault();
      const list = /** @type {HTMLElement} */ (e.currentTarget), all = spots(list), i = all.findIndex((c) => e.clientY < c.getBoundingClientRect().top + c.offsetHeight / 2);
      clear();
      if (i < 0) list.classList.add("obeya-drop-end"); else all[i].classList.add("obeya-drop-before");
      list.dataset.obeyaBefore = String(i < 0 ? col.units.length : col.units.findIndex((/** @type {any} */ u) => u.cards.some((/** @type {any} */ t) => String(t.n) === (all[i].dataset.obeyaN || (/** @type {HTMLElement} */ (all[i].querySelector(".obeya-board-card")) || all[i]).dataset.obeyaN))));
    };
    /** @param {DragEvent} e */
    const drop = (e) => {
      e.preventDefault();
      const d = drag(), list = /** @type {HTMLElement} */ (e.currentTarget);
      if (!d) return;
      let at = +(list.dataset.obeyaBefore || 0);
      if (d.slot === col.slot && d.at < at) at--;
      setDrag(null);
      clear();
      if (!(d.slot === col.slot && d.at === at)) emit("move", { pin: d.pin, to: col.slot, at });
    };
    const units = col.units.map((/** @type {any} */ u, /** @type {number} */ ui) => {
      const cards = u.cards.map((/** @type {any} */ t) => card(x, col, u, ui, t));
      return !u.epic ? cards : html`<li class="obeya-board-group"><div class="obeya-bg-head">${epicId(u.epic)}<b>${u.title}</b><span>${"ships as one" + (u.pinned ? " · Pinned to the front" : "") + (u.fin ? " · " + u.fin + " of " + u.all + " finished" : "")}</span></div><ol class="obeya-bg-list">${cards}</ol></li>`;
    });
    return html`<section class="obeya-board-col" aria-label=${col.title}><div class="obeya-ms-top"><h3>${col.title}</h3><span class="obeya-ms-when">${col.slot}</span><span class="obeya-ms-count">${col.open + " open"}</span></div>
      <${Mini} segs=${col.segs} cls="obeya-big obeya-ms-bar" /><ol class="obeya-board-list" onDragOver=${over} onDrop=${drop}
        onDragLeave=${(/** @type {DragEvent} */ e) => { const list = /** @type {HTMLElement} */ (e.currentTarget); if (!list.contains(/** @type {Node} */ (e.relatedTarget))) list.classList.remove("obeya-drop-end"); }}
        onScroll=${(/** @type {Event} */ e) => { scrolled[ci] = /** @type {HTMLElement} */ (e.currentTarget).scrollTop; }}>${units}${col.units.length ? null : html`<li class="obeya-board-empty">Drop a ticket here</li>`}${col.done.length
          ? [html`<li class="obeya-board-sep">${"Finished · " + col.done.length}</li>`, col.done.map((/** @type {any} */ t) => card(x, col, null, 0, t))] : null}</ol></section>`;
  }
  /** @param {any} x */
  const draw = (x) => {
    if (!x.open) return null;
    if (x.none) {
      return [head("Milestones", null, close), html`<div class="obeya-sheet-body obeya-board-body"><p class="obeya-board-none">${x.none}</p></div>`,
        foot(html`<span></span>`, html`<button class="obeya-btn" type="button" onClick=${press(close)}>Done</button>`)];
    }
    if (!x.cols) {
      return [head("Milestones", x.error ? null : "Reading the releases…", close), html`<div class="obeya-sheet-body obeya-board-body">${x.error ? html`<p class="obeya-no-comments">${x.error}</p>` : null}<div class="obeya-board-cols">${x.error
        ? null : Array.from({ length: 3 }, () => html`<div class="obeya-board-col">${skeleton(7, "obeya-tall")}</div>`)}</div></div>`];
    }
    const auto = html`<button class="obeya-btn obeya-auto" type="button" title="Propose a plan: urgent tickets next, the rest balanced across the releases in waves" disabled=${x.preview || x.planning}
      aria-busy=${x.planning ? "true" : null} onClick=${pressing(() => emit("propose"))}>${icon(WAND)}${x.planning ? "Planning…" : "Auto release"}</button>`;
    const banner = !x.preview ? null : html`<div class="obeya-plan-banner"><p><b>${x.moved ? "Auto release proposes " + x.moved + " moves." : "Everything is already in place."}</b>${x.moved
      ? " " + (x.urgent ? x.urgent + " urgent ticket" + (x.urgent === 1 ? " goes" : "s go") + " next; the" : " The") + " rest are balanced across the releases in waves. Work under way stays put. Nothing is saved until you apply." : " Nothing would move."}</p><button
      class="obeya-btn" type="button" onClick=${press(() => emit("cancel"))}>Cancel</button><button class="obeya-btn obeya-primary" type="button" disabled=${!x.moved || x.applying} aria-busy=${x.applying ? "true" : null}
      onClick=${pressing(() => emit("apply"))}>${x.applying ? "Applying…" : "Apply plan"}</button></div>`;
    const save = html`<span class=${"obeya-off obeya-save-state" + (x.save === "saving" ? " obeya-saving" : "")} id="obeya-board-save">${x.save === "saving" ? "Saving…" : x.save === "saved" ? "✓ All changes saved" : "Changes are saved as you make them."}</span>`;
    return [head("Milestones", (x.live ? "Live now: " + x.live + ". " : "") + "Drag tickets to set their order: it is the order the factory works in. An epic moves and ships as one. New tickets join the backlog, " + x.backlog + ", at the end.", close, auto),
      html`<div class="obeya-sheet-body obeya-board-body">${banner}<div class=${"obeya-board-cols" + (x.preview ? " obeya-previewing" : "")}>${x.cols.map((/** @type {any} */ col, /** @type {number} */ ci) => column(x, col, ci))}</div></div>`,
      foot(save, html`<button class="obeya-btn" type="button" onClick=${press(close)}>Done</button>`)];
  };
  // Asked again after a move or a change: the board says it is busy.
  createEffect(() => isPending(() => releases().data()), (busy) => { board.setAttribute("aria-busy", String(busy)); });
  createEffect(() => m(), () => { board.querySelectorAll(".obeya-board-list").forEach((l, i) => { l.scrollTop = scrolled[i] || 0; }); });
  return html`${() => draw(m())}`;
});
