// Draws the board. A held drag, an arrow or a release picker asks industry to
// move a ticket or its epic; the board is drawn from its answer.
import { createEffect, html, isPending } from "./kit/vendor/solid.js";
import { releases } from "./obeya-data.render.js";
import { ICON, Mini, epicId, foot, head, icon, press, pressing, skeleton, useModel, viewOn } from "./obeya-parts.render.js";
import { landing, model } from "./obeya-board.model.js";

/** An epic the person opened or folded, by its number: the choice holds while the board is used. @type {Map<string, boolean>} */
const EPIC_OPEN = new Map();
/** How long a press is held before a card or an epic lifts, in ms. */
const HOLD = 1000;
/** How far a held press may wander and still lift, in px: a hand is never still. */
const SLOP = 10;
/** How near a column's edge the pointer scrolls it, in px. */
const EDGE = 48;
const WIGGLE = [{ transform: "rotate(0)" }, { transform: "rotate(-1.6deg)" }, { transform: "rotate(1.6deg)" }, { transform: "rotate(0)" }];
/** @param {Event} e */
const eat = (e) => { e.preventDefault(); e.stopPropagation(); };

/**
 * The nearest part of the board under the point that scrolls, the column's
 * list or, on a phone, the board's body.
 * @param {Element | null} at
 */
function scroller(at) {
  for (let e = at; e && !e.matches("dialog"); e = e.parentElement) {
    if (e.scrollHeight > e.clientHeight + 1 && /auto|scroll/.test(getComputedStyle(e).overflowY)) return /** @type {HTMLElement} */ (e);
  }
  return null;
}

/**
 * Hold to drag, by pointer, the same for a mouse, a pen and a touch: a press
 * held for a second wiggles the ticket or the epic and then lifts it, and
 * only then does it follow the pointer. A press let go or moved more than
 * SLOP before that is a press or a scroll, never a move. Letting go drops
 * it where the board shows; Escape or a cancelled pointer puts it back. A
 * completed hold is not also a click. HTML5 drag and drop is not used: a
 * browser starts its own drag after a few pixels, before the hold is done.
 * @param {HTMLElement} node @param {(t: Element) => boolean} own
 * @param {{ lift: () => void, over: (x: number, y: number) => void, drop: () => void, end: () => void }} on
 */
function holdToDrag(node, own, on) {
  let timer = 0, armed = false, roll = 0, x0 = 0, y0 = 0, x = 0, y = 0;
  /** @type {number | undefined} */
  let id;
  /** @type {Animation | null} */
  let wig = null;
  /** @type {HTMLElement | null} */
  let ghost = null;
  const stop = () => { clearTimeout(timer); timer = 0; if (wig) { wig.cancel(); wig = null; } };
  /** @param {boolean} drop */
  const end = (drop) => {
    stop();
    for (const [t, f] of hear) window.removeEventListener(t, f, true);
    node.classList.remove("obeya-holding", "obeya-armed", "obeya-dragging");
    if (!armed) return;
    armed = false;
    cancelAnimationFrame(roll); roll = 0;
    if (ghost) { ghost.remove(); ghost = null; }
    window.addEventListener("click", eat, true);
    setTimeout(() => window.removeEventListener("click", eat, true));
    if (drop) on.drop();
    on.end();
  };
  const lift = () => {
    stop(); armed = true;
    node.classList.replace("obeya-holding", "obeya-armed");
    try { node.setPointerCapture(/** @type {number} */ (id)); } catch (_) { /* a pointer already gone ends on its own */ }
    on.lift();
  };
  // A light copy follows the pointer; the card stays in place, faded.
  const follow = () => {
    if (!ghost) {
      const r = node.getBoundingClientRect();
      ghost = /** @type {HTMLElement} */ (node.cloneNode(true));
      ghost.classList.remove("obeya-armed", "obeya-found");
      ghost.classList.add("obeya-ghost");
      ghost.inert = true;
      ghost.setAttribute("aria-hidden", "true");
      Object.assign(ghost.style, { left: r.left + "px", top: r.top + "px", width: r.width + "px" });
      (node.closest("dialog") || document.body).append(ghost);
      // A dialog may place fixed things from its own corner.
      const g = ghost.getBoundingClientRect();
      x0 -= r.left - g.left; y0 -= r.top - g.top;
      node.classList.add("obeya-dragging");
    }
    ghost.style.transform = "translate(" + (x - x0) + "px, " + (y - y0) + "px)";
    on.over(x, y);
  };
  const scroll = () => {
    roll = 0;
    const s = armed ? scroller(document.elementFromPoint?.(x, y) || null) : null;
    if (!s) return;
    const r = s.getBoundingClientRect(), d = y < r.top + EDGE ? y - r.top - EDGE : y > r.bottom - EDGE ? y - r.bottom + EDGE : 0;
    if (!d) return;
    s.scrollTop += Math.sign(d) * Math.ceil(Math.min(Math.abs(d), EDGE) / 3);
    on.over(x, y);
    roll = requestAnimationFrame(scroll);
  };
  /** @type {[string, (e: any) => void][]} */
  const hear = [
    ["pointermove", (/** @type {PointerEvent} */ e) => {
      if (e.pointerId !== id) return;
      x = e.clientX; y = e.clientY;
      if (timer) { if (Math.hypot(x - x0, y - y0) > SLOP) end(false); return; }
      if (!armed) return;
      follow();
      if (!roll) roll = requestAnimationFrame(scroll);
    }],
    ["pointerup", (/** @type {PointerEvent} */ e) => { if (e.pointerId === id) end(true); }],
    ["pointercancel", (/** @type {PointerEvent} */ e) => { if (e.pointerId === id) end(false); }],
    ["keydown", (/** @type {KeyboardEvent} */ e) => { if (e.key !== "Escape") return; if (armed) { e.preventDefault(); e.stopImmediatePropagation(); } end(false); }],
  ];
  node.addEventListener("pointerdown", (e) => {
    const t = /** @type {Element} */ (e.target);
    if (e.button !== 0 || e.isPrimary === false || !own(t) || t.closest(".obeya-bc-ctl, select")) return;
    end(false);
    id = e.pointerId; x0 = x = e.clientX; y0 = y = e.clientY;
    for (const [k, f] of hear) window.addEventListener(k, f, true);
    node.classList.add("obeya-holding");
    if (!window.matchMedia("(prefers-reduced-motion: reduce)").matches) wig = node.animate(WIGGLE, { duration: 240, iterations: Infinity, easing: "ease-in-out", delay: 150 });
    timer = window.setTimeout(lift, HOLD);
  });
  // Held, a touch moves the card, not the page, and a long press is not a menu.
  node.addEventListener("touchmove", (e) => { if (armed) e.preventDefault(); }, { passive: false });
  node.addEventListener("contextmenu", (e) => { if (timer || armed) e.preventDefault(); });
}

const WAND = '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3 13 10 6M9 3.5V2M12.5 7H14M11.5 4.5l1-1M5.5 2.5l.5 1.5 1.5.5-1.5.5-.5 1.5L5 5l-1.5-.5L5 4z" stroke="currentColor" stroke-width="1.4" fill="none" stroke-linecap="round" stroke-linejoin="round"/></svg>';

export const mount = viewOn((props, ctx, board) => {
  const { emit } = ctx;
  const m = useModel(model, props);
  const close = () => emit("close");
  /** Where a lifted card or epic would land: a column and the unit it goes before. @type {{ slot: string, before: number } | null} */
  let aim = null;
  /** Where each list was scrolled, so a new drawing keeps it. @type {number[]} */
  const scrolled = [];
  const clear = () => { for (const x of board.querySelectorAll(".obeya-drop-before, .obeya-drop-end")) x.classList.remove("obeya-drop-before", "obeya-drop-end"); };
  /** @param {HTMLElement} list */
  const spots = (list) => /** @type {HTMLElement[]} */ ([...list.children].filter((c) => c.matches(".obeya-board-group, .obeya-board-card:not(.obeya-done)")));
  /**
   * Shows where a lifted card or epic would land: before the unit whose
   * middle is below the pointer, or at the end of the list.
   * @param {number} x @param {number} y
   */
  const over = (x, y) => {
    clear();
    aim = null;
    const list = /** @type {HTMLElement | null | undefined} */ (document.elementFromPoint?.(x, y)?.closest(".obeya-board-list"));
    const col = list && board.contains(list) ? m().cols?.find((/** @type {any} */ c) => c.slot === list.dataset.obeyaSlot) : null;
    if (!list || !col) return;
    const all = spots(list), i = all.findIndex((c) => y < c.getBoundingClientRect().top + c.offsetHeight / 2);
    if (i < 0) list.classList.add("obeya-drop-end"); else all[i].classList.add("obeya-drop-before");
    const n = i < 0 ? "" : all[i].dataset.obeyaN || (/** @type {HTMLElement} */ (all[i].querySelector(".obeya-board-card")) || all[i]).dataset.obeyaN;
    aim = { slot: col.slot, before: i < 0 ? col.units.length : col.units.findIndex((/** @type {any} */ u) => u.cards.some((/** @type {any} */ t) => String(t.n) === n)) };
  };
  /**
   * What a card or an epic does when held, moved and let go.
   * @param {any} u @param {any} col @param {number} ui
   */
  const mover = (u, col, ui) => ({
    lift: () => { aim = null; },
    over,
    drop: () => { const at = aim && landing({ slot: col.slot, at: ui }, aim.slot, aim.before); if (aim && at != null) emit("move", { pin: u.pin, to: aim.slot, at }); },
    end: () => { aim = null; clear(); },
  });
  /** @param {any} x @param {any} col @param {any} u @param {number} ui @param {any} t */
  function card(x, col, u, ui, t) {
    const title = html`<button class="obeya-bc-title" type="button" onClick=${press(() => emit("open-ticket", { n: t.n }))}><span class="obeya-id">${"#" + t.n}</span><span class="obeya-t">${t.title}</span></button>`;
    if (!u) return html`<li class="obeya-board-card obeya-done"><span class="obeya-bc-rank">✓</span><div class="obeya-bc-main">${title}<div class="obeya-bc-meta"><span class="obeya-bc-state">✓ Finished</span></div></div></li>`;
    const who = u.epic ? "epic #" + u.epic : "#" + t.n;
    const cls = "obeya-board-card obeya-s-" + t.stage + (t.stage === "review" ? " obeya-almost" : "") + (u.frozen ? " obeya-frozen-card" : "") + (t.from ? " obeya-moved" : "");
    const moves = !x.preview && !u.frozen;
    return html`<li class=${cls} data-obeya-n=${String(t.n)}
      ref=${(/** @type {HTMLElement} */ li) => { if (moves) holdToDrag(li, (k) => k.closest(".obeya-board-card") === li, mover(u, col, ui)); }}>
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
    return html`<li class="obeya-board-group" ref=${(/** @type {HTMLElement} */ g) => { if (moves) holdToDrag(g, (k) => ownG(k, g), mover(u, col, ui)); }}><details class="obeya-bg" data-obeya-epic=${key} ref=${fold}><summary class="obeya-bg-head">${epicId(u.epic)}<b>${u.title}</b><span>${"ships as one" + (u.pinned ? " · Pinned to the front" : "") + (u.fin ? " · " + u.fin + " of " + u.all + " finished" : "")}</span><span class="obeya-bg-count">${u.cards.length + (u.cards.length === 1 ? " ticket" : " tickets")}</span>${moves
        ? rel(x, col, u, "obeya-bc-rel obeya-bg-rel", "Release of epic #" + u.epic, true) : null}</summary><ol class="obeya-bg-list">${cards}</ol></details></li>`;
  }
  /** @param {any} x @param {any} col @param {number} ci */
  function column(x, col, ci) {
    const units = col.units.map((/** @type {any} */ u, /** @type {number} */ ui) => {
      const cards = u.cards.map((/** @type {any} */ t) => card(x, col, u, ui, t));
      return !u.epic ? cards : epic(x, col, u, ui, cards);
    });
    return html`<section class="obeya-board-col" aria-label=${col.title}><div class="obeya-ms-top"><h3>${col.title}</h3><span class="obeya-ms-when">${col.slot}</span><span class="obeya-ms-count">${col.open + " open"}</span></div>
      <${Mini} segs=${col.segs} cls="obeya-big obeya-ms-bar" /><ol class="obeya-board-list" data-obeya-slot=${col.slot}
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
