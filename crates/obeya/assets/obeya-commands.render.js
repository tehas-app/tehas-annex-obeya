// Draws the Commands view: each command, and a form for a new one.
import { html } from "./kit/vendor/solid.js";
import { view } from "./kit/parts.js";
import { foot, head, press, pressing, useModel } from "./obeya-parts.render.js";
import { busy } from "./obeya-kit.js";
import { model } from "./obeya-commands.model.js";

export const mount = view((props, ctx) => {
  const { emit } = ctx;
  const m = useModel(model, props);
  const close = () => emit("close");
  /** @param {SubmitEvent} e */
  const save = (e) => {
    e.preventDefault();
    const f = /** @type {HTMLFormElement} */ (e.currentTarget);
    const field = (/** @type {string} */ sel) => /** @type {HTMLInputElement} */ (f.querySelector(sel));
    busy(field("button"), true);
    emit("save", { name: field("input[type=text], input:not([type])").value.trim().toLowerCase(), text: field("textarea").value.trim(), shared: field("input[type=checkbox]").checked });
  };
  /** @param {any} x */
  const draw = (x) => !x.open ? null : [
    head("Commands", "Type / in any chat to use one. Shared commands show who made them.", close),
    html`<div class="obeya-sheet-body"><div class="obeya-cmd-list">${x.rows.map((/** @type {any} */ c) => html`<div class="obeya-cmd-row"><div class="obeya-cr-main"><b>${"/" + c.name}</b><p>${c.text}</p></div><span
        class=${"obeya-cr-src" + (c.other ? " obeya-other" : "")}>${c.src}</span>${c.own ? [
        html`<button class="obeya-btn" type="button" disabled=${c.busy} aria-busy=${c.busy ? "true" : null} onClick=${pressing(() => emit("share", { name: c.name, shared: !c.shared }))}>${c.shared ? "Stop sharing" : "Share"}</button>`,
        html`<button class="obeya-btn" type="button" disabled=${c.busy} aria-busy=${c.busy ? "true" : null} onClick=${pressing(() => emit("delete", { name: c.name }))}>Delete</button>`,
      ] : null}</div>`)}</div>
      <form class="obeya-cmd-form" onSubmit=${save}><h3>New command</h3><input placeholder="name, like weekly" aria-label="Command name" pattern="[a-z][a-z0-9-]*" required />
        <textarea placeholder="What it does, as you would ask it in a chat" aria-label="What the command does" required rows="2"></textarea>
        <label class="obeya-cmd-share"><input type="checkbox" /> Share with the team</label>
        <button class="obeya-btn obeya-primary" type="submit" disabled=${x.saving} aria-busy=${x.saving ? "true" : null}>${x.saving ? "Saving…" : "Save command"}</button></form></div>`,
    foot(html`<span class="obeya-off">A shared command can be used by everyone in this factory.</span>`, html`<button class="obeya-btn" type="button" onClick=${press(close)}>Done</button>`),
  ];
  return html`${() => draw(m())}`;
});
