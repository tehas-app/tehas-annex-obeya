// Draws the account button and its menu, a native popover.
import { button, el, icon, ICON } from "./obeya-kit.js";

const BYE = '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M6 3H3.5v10H6M10 5l3 3-3 3M13 8H6.5" stroke="currentColor" stroke-width="1.5" fill="none" stroke-linecap="round" stroke-linejoin="round"/></svg>';
const SLASH = '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M5 12.5 11 3.5" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/></svg>';

/** @param {HTMLElement} host @param {import("./obeya-kit.js").Ctx} ctx */
export function mount(host, { emit }) {
  const user = /** @type {HTMLElement} */ (host.querySelector("#obeya-user")), pop = /** @type {any} */ (host.querySelector("#obeya-user-pop"));
  pop.addEventListener("toggle", (/** @type {any} */ e) => user.setAttribute("aria-expanded", String(e.newState === "open")));
  /** @param {string} ic @param {string} text @param {string} verb */
  const item = (ic, text, verb) => {
    const b = icon(button("obeya-up-item", null, () => { if (pop.hidePopover && pop.matches(":popover-open")) pop.hidePopover(); emit(verb); }), ic);
    b.setAttribute("role", "menuitem");
    b.append(text);
    return b;
  };
  return {
    /** @param {any} m */
    update(m) {
      const first = m.login.slice(0, 1).toUpperCase();
      user.replaceChildren(el("i", null, first), el("span", "obeya-login", m.login), el("span", "obeya-caret", "▾"));
      user.setAttribute("aria-label", "Signed in as " + m.login + ". Account menu");
      const head = el("div", "obeya-up-head"), who = el("div");
      who.append(el("b", null, "@" + m.login), el("small", null, "Signed in"));
      head.append(el("i", "obeya-up-av", first), who);
      pop.replaceChildren(head, item(SLASH, "Commands…", "commands"), item(ICON.bin, "Clear my history…", "clear"),
        el("p", "obeya-up-note", m.chats + " chats and " + m.recent + " recently opened tickets"), el("hr"), item(BYE, "Sign out", "signout"));
    },
  };
}
