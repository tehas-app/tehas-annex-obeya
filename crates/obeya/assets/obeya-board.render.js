// Draws the board. A drag, an arrow or a release picker asks industry to
// move a ticket or its epic; the board is drawn from its answer.
import { createEffect, createSignal, html, isPending } from "./kit/vendor/solid.js";
import { releases } from "./obeya-data.render.js";
import { ICON, Mini, epicId, foot, head, icon, press, pressing, skeleton, useModel, viewOn } from "./obeya-parts.render.js";
import { model } from "./obeya-board.model.js";

/** An epic the person opened or folded, by its number: the choice holds while the board is used. @type {Map<string, boolean>} */
const EPIC_OPEN = new Map();
/** How long a press is held before a card or an epic drags, in ms. */
const HOLD = 1000;
const WIGGLE = [{ transform: "rotate(0)" }, { transform: "rotate(-1.6deg)" }, { transform: "rotate(1.6deg)" }, { transform: "rotate(0)" }];

/**
 * Hold to drag: a press held for a second wiggles the ticket or the epic
 * and then lifts it, and only then does it drag. A press let go or moved
 * before that is a press or a scroll, never a move, and a completed hold is
 * not also a click.
 * @param {HTMLElement} node @param {(t: Element) => boolean} own
 */
function holdToDrag(node, own) {
  let timer = 0, armed = false, swallow = false, x0 = 0, y0 = 0;
  /** @type {Animation | null} */
  let wig = null;
  const stop = () => { clearTimeout(timer); timer = 0; if (wig) { wig.cancel(); wig = null; } };
  const reset = () => { stop(); armed = false; node.classList.remove("obeya-armed", "obeya-holding"); };
  /** @param {Event} e */
  const mine = (e) => own(/** @type {Element} */ (e.target));
  node.addEventListener("pointerdown", (e) => {
    if (e.button !== 0 || !mine(e) || /** @type {Element} */ (e.target).closest(".obeya-bc-ctl, select")) return;
    reset(); swallow = false; x0 = e.clientX; y0 = e.clientY;
    node.classList.add("obeya-holding");
    if (!window.matchMedia("(prefers-reduced-motion: reduce)").matches) wig = node.animate(WIGGLE, { duration: 240, iterations: Infinity, easing: "ease-in-out", delay: 150 });
    timer = window.setTimeout(() => { stop(); armed = swallow = true; node.classList.replace("obeya-holding", "obeya-armed"); }, HOLD);
  });
  node.addEventListener("pointermove", (e) => { if (timer && Math.hypot(e.clientX - x0, e.clientY - y0) > 6) reset(); });
  node.addEventListener("pointerup", reset);
  node.addEventListener("pointercancel", () => { if (!armed) reset(); });
  node.addEventListener("click", (e) => { if (swallow) { swallow = false; e.preventDefault(); e.stopPropagation(); } }, true);
  node.addEventListener("dragstart", (e) => { if (!mine(e)) return; if (!armed) { e.preventDefault(); reset(); } else stop(); }, true);
  node.addEventListener("dragend", () => { reset(); swallow = false; });
}
/** Whether a drag may start: only from a hold. @param {DragEvent} e */
const lifted = (e) => { const ok = /** @type {HTMLElement} */ (e.currentTarget).classList.contains("obeya-armed"); if (!ok) e.preventDefault(); return ok; };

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
    const moves = !x.preview && !u.frozen;
    return html`<li class=${cls} data-obeya-n=${String(t.n)} draggable=${String(moves)}
      ref=${(/** @type {HTMLElement} */ li) => { if (moves) holdToDrag(li, (k) => k.closest(".obeya-board-card") === li); }}
      onDragStart=${(/** @type {DragEvent} */ e) => {
        if (!lifted(e)) return;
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
        onClick=${press(() => emit("move", { pin: u.pin, to: col.slot, at: ui + 1 }))}>↓</button>${u.epic ? null : rel(x, col, u, "obeya-bc-rel", "Release of #" + t.n)}</div></li>`;
  }
  /**
   * A release picker. In an epic, the release is the epic's, chosen on its
   * head, where a press on it does not fold the epic.
   * @param {any} x @param {any} col @param {any} u @param {string} cls @param {string} label @param {boolean} [head]
   */
  const rel = (x, col, u, cls, label, head) => html`<select class=${cls} aria-label=${label}
    onClick=${(/** @type {Event} */ e) => { if (head) { e.stopPropagation(); e.preventDefault(); } }} onMouseDown=${(/** @type {Event} */ e) => { if (head) e.stopPropagation(); }}
    onChange=${(/** @type {Event} */ e) => emit("move", { pin: u.pin, to: /** @type {HTMLSelectElement} */ (e.currentTarget).value, at: -1 })}>${x.releases.map((/** @type {any} */ r) =>
      html`<option value=${r.slot} selected=${r.slot === col.slot}>${r.label}</option>`)}</select>`;
  /**
   * An epic: its tickets framed together, moved as one. It folds to its head
   * (a native <details>); held by its head, the whole epic drags.
   * @param {any} x @param {any} col @param {any} u @param {number} ui @param {unknown} cards
   */
  function epic(x, col, u, ui, cards) {
    const moves = !x.preview && !u.frozen, key = String(u.epic);
    /** @param {Element} k @param {HTMLElement} g */
    const ownG = (k, g) => !k.closest(".obeya-board-card") && k.closest(".obeya-board-group") === g;
    /** @param {HTMLDetailsElement} d */
    const fold = (d) => {
      d.open = EPIC_OPEN.get(key) ?? true;
      d.dataset.obeyaWant = String(d.open);
      // A toggle the board did not ask for is the person's.
      d.addEventListener("toggle", () => { if (String(d.open) !== d.dataset.obeyaWant) { EPIC_OPEN.set(key, d.open); d.dataset.obeyaWant = String(d.open); } });
    };
    return html`<li class="obeya-board-group" draggable=${String(moves)} ref=${(/** @type {HTMLElement} */ g) => { if (moves) holdToDrag(g, (k) => ownG(k, g)); }}
      onDragStart=${(/** @type {DragEvent} */ e) => {
        const g = /** @type {HTMLElement} */ (e.currentTarget);
        if (!ownG(/** @type {Element} */ (e.target), g) || !lifted(e)) return;
        setDrag({ pin: u.pin, slot: col.slot, at: ui });
        g.classList.add("obeya-dragging");
        if (e.dataTransfer) { e.dataTransfer.effectAllowed = "move"; e.dataTransfer.setData("text/plain", "#" + u.epic); }
      }}
      onDragEnd=${(/** @type {DragEvent} */ e) => { setDrag(null); /** @type {HTMLElement} */ (e.currentTarget).classList.remove("obeya-dragging"); clear(); }}><details class="obeya-bg" data-obeya-epic=${key} ref=${fold}><summary class="obeya-bg-head">${epicId(u.epic)}<b>${u.title}</b><span>${"ships as one" + (u.pinned ? " · Pinned to the front" : "") + (u.fin ? " · " + u.fin + " of " + u.all + " finished" : "")}</span><span class="obeya-bg-count">${u.cards.length + (u.cards.length === 1 ? " ticket" : " tickets")}</span>${moves
        ? rel(x, col, u, "obeya-bc-rel obeya-bg-rel", "Release of epic #" + u.epic, true) : null}</summary><ol class="obeya-bg-list">${cards}</ol></details></li>`;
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
      return !u.epic ? cards : epic(x, col, u, ui, cards);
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
    const auto = html`<button class="obeya-btn obeya-auto" type="button" title=${x.autoTitle} disabled=${x.preview || x.planning}
      aria-busy=${x.planning ? "true" : null} onClick=${pressing(() => emit("propose"))}>${icon(WAND)}${x.planning ? "Planning…" : "Auto release"}</button>`;
    const banner = !x.preview ? null : html`<div class="obeya-plan-banner"><p><b>${x.moved ? "Auto release proposes " + x.moved + " moves." : "Everything is already in place."}</b>${" " + x.plan}</p><button
      class="obeya-btn" type="button" onClick=${press(() => emit("cancel"))}>Cancel</button><button class="obeya-btn obeya-primary" type="button" disabled=${!x.moved || x.applying} aria-busy=${x.applying ? "true" : null}
      onClick=${pressing(() => emit("apply"))}>${x.applying ? "Applying…" : "Apply plan"}</button></div>`;
    const save = html`<span class=${"obeya-off obeya-save-state" + (x.save === "saving" ? " obeya-saving" : "")} id="obeya-board-save">${x.save === "saving" ? "Saving…" : x.save === "saved" ? "✓ All changes saved" : "Changes are saved as you make them."}</span>`;
    return [head("Milestones", x.lead, close, auto),
      html`<div class="obeya-sheet-body obeya-board-body">${banner}<div class=${"obeya-board-cols" + (x.preview ? " obeya-previewing" : "")}>${x.cols.map((/** @type {any} */ col, /** @type {number} */ ci) => column(x, col, ci))}</div></div>`,
      foot(save, html`<button class="obeya-btn" type="button" onClick=${press(close)}>Done</button>`)];
  };
  // Asked again after a move or a change: the board says it is busy.
  createEffect(() => isPending(() => releases().data()), (busy) => { board.setAttribute("aria-busy", String(busy)); });
  // A column whose tickets all fit shows its epics open; one that does not
  // fit starts with them folded. An epic the person opened or folded keeps
  // that.
  createEffect(() => m(), () => {
    board.querySelectorAll(".obeya-board-list").forEach((l, i) => {
      const folds = /** @type {HTMLDetailsElement[]} */ ([...l.querySelectorAll("details.obeya-bg")]).filter((d) => !EPIC_OPEN.has(d.dataset.obeyaEpic || ""));
      if (folds.length && l.scrollHeight > l.clientHeight + 1) for (const d of folds) { d.dataset.obeyaWant = "false"; d.open = false; }
      l.scrollTop = scrolled[i] || 0;
    });
  });
  return html`${() => draw(m())}`;
});
