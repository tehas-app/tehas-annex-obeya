// Draws the Commands view: each command, and a form for a new one.
import { button, busy, el } from "./obeya-kit.js";
import { foot, head } from "./obeya-sheet.js";

/** @param {HTMLElement} host @param {import("./obeya-kit.js").Ctx} ctx */
export function mount(host, { emit }) {
  const close = () => emit("close");
  return {
    /** @param {any} m */
    update(m) {
      if (!m.open) return host.replaceChildren();
      const body = el("div", "obeya-sheet-body"), list = el("div", "obeya-cmd-list");
      for (const c of m.rows) {
        const r = el("div", "obeya-cmd-row"), t = el("div", "obeya-cr-main");
        t.append(el("b", null, "/" + c.name), el("p", null, c.text));
        r.append(t, el("span", "obeya-cr-src" + (c.other ? " obeya-other" : ""), c.src));
        if (c.own) {
          const sh = button("obeya-btn", c.shared ? "Stop sharing" : "Share", () => { busy(sh, true); emit("share", { name: c.name, shared: !c.shared }); });
          const del = button("obeya-btn", "Delete", () => { busy(del, true); emit("delete", { name: c.name }); });
          if (c.busy) { busy(sh, true); busy(del, true); }
          r.append(sh, del);
        }
        list.append(r);
      }
      const form = el("form", "obeya-cmd-form"), nm = el("input"), tx = el("textarea"), shl = el("label", "obeya-cmd-share"), cb = el("input");
      const save = el("button", "obeya-btn obeya-primary", m.saving ? "Saving…" : "Save command");
      nm.placeholder = "name, like weekly";
      nm.setAttribute("aria-label", "Command name");
      nm.pattern = "[a-z][a-z0-9-]*";
      nm.required = true;
      tx.placeholder = "What it does, as you would ask it in a chat";
      tx.setAttribute("aria-label", "What the command does");
      tx.required = true;
      tx.rows = 2;
      cb.type = "checkbox";
      shl.append(cb, " Share with the team");
      save.type = "submit";
      if (m.saving) busy(save, true);
      form.append(el("h3", null, "New command"), nm, tx, shl, save);
      form.addEventListener("submit", (e) => {
        e.preventDefault();
        busy(save, true);
        emit("save", { name: nm.value.trim().toLowerCase(), text: tx.value.trim(), shared: cb.checked });
      });
      body.append(list, form);
      host.replaceChildren(head("Commands", "Type / in any chat to use one. Shared commands show who made them.", close), body,
        foot(el("span", "obeya-off", "A shared command can be used by everyone in this factory."), button("obeya-btn", "Done", close)));
    },
  };
}
