// Draws the account menu, a native popover. Its button stays the node
// the page put there.
import { createSignal, html } from "./kit/vendor/solid.js";
import { ICON, icon, useModel, viewOn } from "./obeya-parts.render.js";
import { model } from "./obeya-account.model.js";

const BYE = '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M6 3H3.5v10H6M10 5l3 3-3 3M13 8H6.5" stroke="currentColor" stroke-width="1.5" fill="none" stroke-linecap="round" stroke-linejoin="round"/></svg>';
const TOUR = '<svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="8" r="5.8" stroke="currentColor" stroke-width="1.4" fill="none"/><path d="m10.2 5.8-1.3 3.1-3.1 1.3 1.3-3.1z" stroke="currentColor" stroke-width="1.3" fill="none" stroke-linejoin="round"/></svg>';
const SLASH = '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M5 12.5 11 3.5" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/></svg>';

export const mount = viewOn((props, ctx) => {
  const { emit } = ctx;
  const m = useModel(model, props);
  const user = ctx.first.filter((n) => n instanceof Element && n.id === "obeya-user");
  const [pop, setPop] = createSignal(/** @type {HTMLElement | null} */ (null));
  /** @param {string} ic @param {string} text @param {string} verb */
  const item = (ic, text, verb) => html`<button class="obeya-up-item" type="button" role="menuitem" onClick=${(/** @type {MouseEvent} */ e) => {
    e.stopPropagation();
    const p = pop();
    if (p && p.hidePopover && p.matches(":popover-open")) p.hidePopover();
    emit(verb);
  }}>${icon(ic)}${text}</button>`;
  return html`${user}<div class="obeya-user-pop" id="obeya-user-pop" role="menu" popover ref=${(/** @type {HTMLElement} */ e) => setPop(() => e)}
    onToggle=${(/** @type {ToggleEvent} */ e) => { for (const u of user) /** @type {Element} */ (u).setAttribute("aria-expanded", String(e.newState === "open")); }}>
    <div class="obeya-up-head"><i class="obeya-up-av">${() => m().login.slice(0, 1).toUpperCase()}</i><div><b>${() => "@" + m().login}</b><small>Signed in</small></div></div>
    ${item(SLASH, "Commands…", "commands")}${item(TOUR, "Take the tour", "tour")}${item(ICON.bin, "Clear my history…", "clear")}
    <p class="obeya-up-note">${() => m().chats + " chats and " + m().recent + " recently opened tickets"}</p><hr />${item(BYE, "Sign out", "signout")}</div>`;
});
