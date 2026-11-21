// The change card, as the chat draws it under the helper's line: the
// ticket's text with what would change marked, before the person presses.
// Loaded the first time the chat shows one.
import { html } from "./kit/vendor/solid.js";
import { press } from "./obeya-parts.render.js";
import { css } from "./obeya-kit.js";
import { headOf, lines } from "./obeya-edit.model.js";

/**
 * A change to ticket `e.n`'s title and text, marked line by line; the
 * lines that stay fold away when there are more than two.
 * @param {{ n: number, titleWas: string, title: string, was: string, body: string, state: string, shaped?: string | null }} e @param {(verb: string, detail?: any) => void} emit
 */
export function edit(e, emit) {
  css("obeya-edit");
  const runs = lines(e.was || "", e.body || "").map((r) => r.kind === "same"
    ? r.lines.length > 2
      ? html`<details class="obeya-edit-same"><summary>${r.lines.length + " lines unchanged"}</summary>${r.lines.map((l) => html`<div>${l || " "}</div>`)}</details>`
      : r.lines.map((l) => html`<div class="obeya-edit-kept">${l || " "}</div>`)
    : r.lines.map((l) => (r.kind === "out" ? html`<del class="obeya-edit-out">${l || " "}</del>` : html`<ins class="obeya-edit-in">${l || " "}</ins>`)));
  const retitled = e.title !== e.titleWas;
  return html`<div class=${"obeya-edit obeya-edit-" + e.state}><div class="obeya-edit-head">${headOf(e.n, e.state) + (e.shaped ? " · " + e.shaped : "")}</div>
    <div class="obeya-edit-body"><h3>${retitled ? [html`<del class="obeya-edit-out">${e.titleWas}</del>`, " ", html`<ins class="obeya-edit-in">${e.title}</ins>`] : e.title}</h3><div class="obeya-edit-lines">${runs}</div></div>${e.state === "open"
      ? html`<div class="obeya-edit-foot"><button class="obeya-btn" type="button" onClick=${press(() => emit("change"))}>Change it</button></div>` : null}</div>`;
}
