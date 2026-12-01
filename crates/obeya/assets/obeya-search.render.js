// Draws the search results; a click outside folds them. The page reads the
// box itself, so words typed before this loads count: the box, its icon and
// its key stay the nodes the page put there.
import { createEffect, html, onCleanup } from "./kit/vendor/solid.js";
import { press, useModel, viewOn } from "./obeya-parts.render.js";
import { model } from "./obeya-search.model.js";
import { SEARCH_UNREAD } from "./obeya-text.js";
/** @import { Group, Hit, Search } from "./obeya-types" */

export const mount = viewOn((props, { emit, first }, host) => {
  const m = useModel(model, props);
  const kept = first.filter((n) => !(n instanceof Element && n.id === "obeya-results"));
  const q = /** @type {HTMLInputElement | undefined} */ (kept.find((n) => n instanceof Element && n.id === "obeya-q"));
  let res = /** @type {HTMLElement | null} */ (null);
  /** @param {MouseEvent} e */
  const outside = (e) => { if (res && !res.hidden && !host.contains(/** @type {Node} */ (e.target))) emit("fold"); };
  document.addEventListener("click", outside);
  onCleanup(() => document.removeEventListener("click", outside));
  /** @param {Hit} x */
  const go = (x) => ("n" in x ? emit("open-ticket", { n: x.n }) : emit("open-at", { cid: x.cid, seq: x.seq }));
  /** @param {Group} g */
  const group = (g) => !g.hits.length ? null : [
    html`<div class="obeya-res-head">${g.title}<span>${String(g.hits.length)}</span></div>`,
    g.hits.slice(0, 7).map((x) => html`<button class=${"obeya-hit " + x.cls} type="button" onClick=${press(() => go(x))}><span class="obeya-where"><span class="obeya-dot"></span><b>${x.where}</b></span><span class="obeya-snip">${"n" in x
      ? html`<span class="obeya-num">${"#" + x.n}</span>` : null}<span>${x.snip[0]}${x.snip[1] ? html`<mark>${x.snip[1]}</mark>` : null}${x.snip[2]}</span>${x.related ? html`<span class="obeya-near-tag">related</span>` : null}</span></button>`),
    g.hits.length > 7 ? html`<button class="obeya-all" type="button" onClick=${press(() => emit("list", { in: g.kind }))}>${"View all " + g.hits.length}</button>` : null,
  ];
  /** @param {Search} x */
  const draw = (x) => {
    if (!x.open) return null;
    if (x.searching) return html`<p class="obeya-searching">Searching…</p>`;
    if (!x.tickets.length && !x.messages.length) return html`<p class="obeya-res-none">${x.down ? SEARCH_UNREAD : "Nothing found for “" + x.q + "”. Try another word."}</p>`;
    return x.groups.map(group);
  };
  createEffect(() => m().q, (text) => { if (q && q.value.trim() !== text && document.activeElement !== q) q.value = text; });
  return html`${kept}<div id="obeya-results" role="region" aria-label="Search results" ref=${(/** @type {HTMLElement} */ e) => { res = e; }} hidden=${() => !m().open}>${() => draw(m())}</div>`;
});
