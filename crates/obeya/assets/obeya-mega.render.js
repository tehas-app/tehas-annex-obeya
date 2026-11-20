// Draws a mega menu, in the top layer; placeholders while it is read.
import { createEffect, html } from "./kit/vendor/solid.js";
import { ICON, Mini, icon, inner, num, press, skeleton, useModel, viewOn } from "./obeya-parts.render.js";
import { DOWN } from "./obeya-text.js";
import { model } from "./obeya-mega.model.js";

/** @type {Record<string, string>} */
const LABEL = { tasks: "Tasks", milestones: "Milestones", pins: "Pinned chats" };
/** @type {Record<string, string>} */
const COLS = { tasks: "6", milestones: "3", pins: "cards" };

export const mount = viewOn((props, ctx, host) => {
  const { emit } = ctx;
  const m = useModel(model, props);
  /** @param {string} verb @param {any} [d] */
  const go = (verb, d) => press(() => { emit("close"); emit(verb, d); });
  /** @param {string} title @param {string} sub @param {unknown} acts */
  const head = (title, sub, acts) => html`<div class="obeya-mega-head"><div><h2>${title}</h2><p>${sub}</p></div><div class="obeya-mega-actions">${acts}</div></div>`;
  /** @param {any} x @param {string} which */
  const anchor = (x, which) => {
    const on = !!x.anchors[which];
    return html`<button class=${"obeya-btn obeya-anchor" + (on ? " obeya-on" : "")} type="button" aria-pressed=${String(on)}
      title=${on ? "Stop keeping it open under the bar" : "Keep it open under the bar, just for you"} onClick=${press(() => emit("anchor", { which, on: !on }))}>${icon(ICON.anchor)}${on ? "Anchored" : "Anchor under the bar"}</button>`;
  };
  /** @param {number} n @param {string} title @param {string} [cls] @param {string} [w] */
  const row = (n, title, cls, w) => html`<button class=${"obeya-mega-row" + (cls ? " " + cls : "")} type="button" title=${title} onClick=${go("open-ticket", { n })}><span class="obeya-id">${"#" + n}</span><span class="obeya-t">${title}</span>${w ? html`<span class="obeya-m">${w}</span>` : null}</button>`;
  /** @param {string} cls @param {string} text @param {(e: MouseEvent) => void} fn */
  const btn = (cls, text, fn) => html`<button class=${cls} type="button" onClick=${fn}>${text}</button>`;
  /** @param {any} x */
  const draw = (x) => {
    if (!x.which) return null;
    if (x.down) return html`<p class="obeya-col-none">${DOWN}</p>`;
    const grid = (/** @type {unknown} */ body) => html`<div class=${"obeya-mega-grid obeya-cols-" + COLS[x.which]}>${body}</div>`;
    if (!x.ready) return [skeleton(1, "obeya-head-skel"), grid(Array.from({ length: x.which === "tasks" ? 6 : 3 }, () => html`<div class="obeya-mega-col">${skeleton(4)}</div>`))];
    if (x.which === "tasks") {
      return [head("Tasks", x.open + " open tickets" + (x.toward ? ", toward " + x.toward : "") + ". Pick one to talk about it.",
        [anchor(x, "tasks"), btn("obeya-btn", "View all tasks", go("list", { kind: "tasks" }))]),
      grid(x.cols.map((/** @type {any} */ c) => html`<section class=${"obeya-mega-col obeya-s-" + c.k}><div class="obeya-col-head"><span class="obeya-dot"></span><b>${c.name}</b><span class="obeya-col-n">${String(c.n)}</span></div>
        <p class="obeya-col-about">${c.about}</p>${c.n ? null : html`<p class="obeya-col-none">Nothing here right now.</p>`}${c.rows.map((/** @type {any} */ t) => row(t.n, t.title))}${c.n > c.rows.length
          ? btn("obeya-col-all", "View all " + c.n, go("list", { kind: "stage", stage: c.k })) : null}</section>`))];
    }
    if (x.which === "milestones") {
      return [head("Milestones", (x.live ? "Live now: " + x.live + ". " : "") + "Below, the releases the factory works toward and the tickets in each.",
        [anchor(x, "milestones"), btn("obeya-btn", "Open the Milestones view", go("board")), btn("obeya-btn obeya-primary", "View all tickets", go("list", { kind: "release", release: "all" }))]),
      x.none ? html`<p class="obeya-col-none">${x.none}</p>` : grid(x.cols.map((/** @type {any} */ c) => html`<section class="obeya-mega-col obeya-rel-col"><div class="obeya-col-head"><b>${c.title}</b><span class="obeya-col-when">${c.slot}</span></div>
        <${Mini} segs=${c.segs} cls="obeya-big" /><p class="obeya-col-about">${c.done + " of " + c.total + " tickets finished"}</p>${c.rows.map((/** @type {any} */ t) => row(t.n, t.title, "obeya-s-" + t.stage, t.words))}${c.total > c.rows.length
          ? btn("obeya-col-all", "View all " + c.total + " tickets", go("list", { kind: "release", release: c.slot })) : null}</section>`))];
    }
    return [head("Pinned chats", x.cards.length + " of 5 pinned. Pin a chat from its header or its row in the side.", [btn("obeya-btn", "View all chats", go("list", { kind: "chats" }))]),
      x.cards.length ? grid(x.cards.map((/** @type {any} */ c) => html`<button class=${"obeya-pin-card " + c.cls + (c.unread ? " obeya-unread" : "")} type="button" aria-current=${String(c.current)} onClick=${go("open-chat", { cid: c.cid })}>
        <div class="obeya-pc-top">${c.n ? num(c.n, c.epic) : html`<span class="obeya-id obeya-chip">${c.chip}</span>`}<span class=${"obeya-tag " + c.cls}>${c.kind}</span><span class="obeya-pc-when">${c.when}</span></div>
        <b class="obeya-pc-title">${c.title}</b><p class="obeya-pc-last">${c.state}</p>${inner("obeya-unpin", "Unpin " + c.name, () => emit("pin", { cid: c.cid, on: false }), "×", "Unpin")}</button>`))
        : html`<p class="obeya-col-none">Nothing pinned yet.</p>`];
  };
  // The menu is a popover="manual" of the shell's, shown while one is open.
  createEffect(() => m().which, (which) => {
    const pop = /** @type {any} */ (host);
    if (which) host.setAttribute("aria-label", LABEL[which]);
    if (which && pop.showPopover && !host.matches(":popover-open")) pop.showPopover();
    if (!which && pop.hidePopover && host.matches(":popover-open")) pop.hidePopover();
  });
  return html`${() => draw(m())}`;
});
