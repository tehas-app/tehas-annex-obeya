// The draft card, as the chat draws it under the helper's line. Loaded the
// first time the chat shows one.
import { html } from "./kit/vendor/solid.js";
import { md, press, pressing } from "./obeya-parts.render.js";
import { css } from "./obeya-kit.js";
import { DOWN } from "./obeya-text.js";

/**
 * The wizard's ticket before it is filed: its text, its split into
 * sub-tickets, and the presses that file it, keep it or change it.
 * @param {number} seq @param {any} d @param {(verb: string, detail?: any) => void} emit
 */
export function draft(seq, d, emit) {
  css("obeya-draft");
  const on = d.subs.filter((/** @type {any} */ x) => x.on).length;
  const split = !d.subs.length ? null : html`<div class="obeya-split"><div class="obeya-split-head"><b>${d.split ? "Split into " + on + " sub-ticket" + (on === 1 ? "" : "s") : "Kept as one ticket"}</b><button class="obeya-link" type="button"
      onClick=${press(() => emit("draft", { seq, split: !d.split, subs: d.subs.map((/** @type {any} */ x) => x.on) }))}>${d.split ? "Keep it as one ticket" : "Split it again"}</button></div>${d.split ? [
      html`<p class="obeya-split-why">${"Each one is small enough to build and review on its own. They are filed under " + (d.epic ? "epic #" + d.epic : "this ticket") + ", in this order."}</p>`,
      html`<ol class="obeya-subs">${d.subs.map((/** @type {any} */ x, /** @type {number} */ i) => html`<li><label><input type="checkbox" checked=${x.on}
        onChange=${(/** @type {Event} */ e) => emit("draft", { seq, split: true, subs: d.subs.map((/** @type {any} */ y, /** @type {number} */ k) => (k === i ? /** @type {HTMLInputElement} */ (e.currentTarget).checked : y.on)) })} /><span
        class="obeya-sub-n">${String(i + 1)}</span><span class=${x.on ? "" : "obeya-off"}>${x.title}</span></label>${x.html
        ? html`<details class="obeya-sub-text"><summary>What and Done when</summary>${md(x.html, "obeya-md")}</details>` : null}</li>`)}</ol>`,
    ] : null}</div>`;
  return html`<div class="obeya-draft"><div class="obeya-draft-head"><span><span class=${"obeya-tag " + (d.bug ? "obeya-s-stop" : "obeya-s-plan")}>${d.bug ? "Problem" : "Idea"}</span>${d.epic ? "  part of #" + d.epic : ""}</span><span>${"Asked by @" + d.login + " · not filed yet" + (d.shaped ? " · " + d.shaped : "")}</span></div>
    <div class="obeya-draft-body"><h3>${d.title}</h3>${md(d.html, "obeya-md")}</div>${split}
    <div class="obeya-draft-foot"><button class="obeya-btn obeya-primary" type="button" disabled=${d.busy || !d.can} aria-busy=${d.busy ? "true" : null} title=${d.can ? null : d.down ? DOWN : "You cannot file tickets in this factory."}
      onClick=${pressing((e) => { /** @type {HTMLElement} */ (e.currentTarget).textContent = "Filing…"; emit("file", { seq }); })}>${d.busy ? "Filing…" : d.file}</button><button class="obeya-btn" type="button"
      onClick=${press(() => emit("change"))}>Change it</button><button class="obeya-btn" type="button" disabled=${d.keeping} aria-busy=${d.keeping ? "true" : null} onClick=${pressing(() => emit("keep", { seq }))}>Keep as draft</button></div></div>`;
}
