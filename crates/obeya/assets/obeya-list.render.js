// Draws the list: a table whose column heads sort it; a row opens
// (obeya-types.d.ts, ListModel).
import { createEffect, html } from "./kit/vendor/solid.js";
import { leftOutLine, part, press, skeleton, useModel, viewOn } from "./obeya-parts.render.js";
import { model } from "./obeya-list.model.js";
/** @import { ListModel, ListShown } from "./obeya-types" */

export const mount = viewOn((props, ctx) => {
  const { emit } = ctx;
  const all = useModel(model, props);
  const m = part((prev) => (all().open || !prev ? all() : prev));
  /** @type {HTMLInputElement | null} */
  let filter = null;
  /** @param {ListShown} x */
  const table = (x) => html`<table><thead><tr>${x.cols.map((c) => html`<th scope="col" aria-sort=${c.key === x.sort ? (x.dir === "desc" ? "descending" : "ascending") : null}><button type="button"
      onClick=${press(() => emit("sort", { sort: c.key, dir: c.key === x.sort ? (x.dir === "desc" ? "asc" : "desc") : c.dir || "asc" }))}>${c.label}</button></th>`)}</tr></thead>
    <tbody>${x.rows.map((r) => html`<tr tabindex="0" aria-current=${r.current ? "true" : null} onClick=${() => emit("open", r.open)}
      onKeyDown=${(/** @type {KeyboardEvent} */ e) => { if (e.key === "Enter") emit("open", r.open); }}>${r.cells.map((v, i) =>
        html`<td class=${x.cols[i].cls || null}>${typeof v != "object" ? String(v) : "tag" in v ? html`<span class=${"obeya-tag " + v.cls}>${v.tag}</span>` : [v.mark[0], v.mark[1] ? html`<mark>${v.mark[1]}</mark>` : null, v.mark[2]]}</td>`)}</tr>`)}</tbody></table>`;
  /** @param {ListModel} x */
  const body = (x) => !x.open ? null : x.down ? html`<p class="obeya-list-none">${x.down}</p>` : !x.ready ? skeleton(8, "obeya-list-skel")
    : [leftOutLine(x.leftOut), x.places && html`<p class="obeya-no-comments">${x.places}</p>`, !x.rows.length ? html`<p class="obeya-list-none">Nothing matches that filter.</p>` : table(x)];
  createEffect(() => m().filter, (f) => { if (filter && f !== undefined && filter.value !== f) filter.value = f; });
  return html`<div class="obeya-list-head">
      <h2 id="obeya-list-title">${() => m().title}<small>${() => m().sub}</small></h2>
      <input id="obeya-list-filter" type="search" placeholder="Filter" aria-label="Filter the list" ref=${(/** @type {HTMLInputElement} */ f) => {
        filter = f;
        // Its own listener: an input event need not bubble to the island.
        f.addEventListener("input", () => emit("filter", { filter: f.value }));
      }} />
      <button class="obeya-close" id="obeya-list-close" type="button" aria-label="Close" onClick=${press(() => emit("close"))}>&times;</button>
    </div>
    <div class="obeya-list-body" id="obeya-list-body">${() => body(m())}</div>
    <div class="obeya-list-foot">Click a column to sort. Click a row to open it.</div>`;
});
