// Draws the anchored band: stage pills, and each release with its bar.
import { createEffect, html } from "./kit/vendor/solid.js";
import { ICON, Mini, icon, press, useModel, viewOn } from "./obeya-parts.render.js";
import { DOWN } from "./obeya-text.js";
import { model } from "./obeya-dock.model.js";

export const mount = viewOn((props, ctx, host) => {
  const { emit } = ctx;
  const m = useModel(model, props);
  /** @param {string} which @param {string} label */
  const lead = (which, label) => html`<div class="obeya-dock-lead"><button class="obeya-dock-anchor" type="button" title=${"Unanchor " + label} aria-label=${"Unanchor " + label}
      onClick=${press(() => emit("anchor", { which, on: false }))}>${icon(ICON.anchor)}</button><button class="obeya-dock-name" type="button" onClick=${press(() => emit("menu", { which }))}>${label}</button></div>`;
  /** @param {any} x */
  const draw = (x) => {
    if (x.down) return html`<p class="obeya-dock-row">${DOWN}</p>`;
    return [
      x.tasks ? html`<div class="obeya-dock-row">${lead("tasks", "Tasks")}<div class="obeya-dock-items">${x.tasks.map((/** @type {any} */ t, /** @type {number} */ i) => [
        i ? html`<span class="obeya-join"></span>` : null,
        html`<button class=${"obeya-stage obeya-s-" + t.k} type="button" data-obeya-name=${t.name} aria-label=${t.name + ", " + t.n}
          onClick=${press(() => emit("list", { kind: "stage", stage: t.k }))}><span class="obeya-dot"></span><span class="obeya-lbl">${t.name}</span><b>${String(t.n)}</b></button>`,
      ])}</div></div>` : null,
      x.releases ? html`<div class="obeya-dock-row">${lead("milestones", "Milestones")}<div class="obeya-dock-items">${x.releases.map((/** @type {any} */ r) =>
        html`<button class="obeya-dock-rel" type="button" title=${r.title + ": " + r.says} onClick=${press(() => emit("list", { kind: "release", release: r.slot }))}><b>${r.title}</b><${Mini} segs=${r.segs} /><span>${r.done + "/" + r.total}</span></button>`)}</div></div>` : null,
    ];
  };
  createEffect(() => !m().tasks && !m().releases, (off) => { host.hidden = off; });
  return html`${() => draw(m())}`;
});
