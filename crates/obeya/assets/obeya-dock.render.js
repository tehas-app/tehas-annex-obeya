// Draws the anchored band: stage pills, and each release with its bar.
import { button, el, icon, mini } from "./obeya-kit.js";
import { DOWN } from "./obeya-text.js";
import { ANCHOR } from "./obeya-mega.render.js";

/** @param {HTMLElement} host @param {import("./obeya-kit.js").Ctx} ctx */
export function mount(host, { emit }) {
  /** @param {string} which @param {string} label */
  const lead = (which, label) => {
    const l = el("div", "obeya-dock-lead");
    const un = icon(button("obeya-dock-anchor", null, () => emit("anchor", { which, on: false })), ANCHOR);
    un.title = "Unanchor " + label;
    un.setAttribute("aria-label", "Unanchor " + label);
    l.append(un, button("obeya-dock-name", label, () => emit("menu", { which })));
    return l;
  };
  return {
    /** @param {any} m */
    update(m) {
      host.replaceChildren();
      host.hidden = !m.tasks && !m.releases;
      if (m.down) return host.append(el("p", "obeya-dock-row", DOWN));
      if (m.tasks) {
        const row = el("div", "obeya-dock-row"), items = el("div", "obeya-dock-items");
        m.tasks.forEach((/** @type {any} */ x, /** @type {number} */ i) => {
          if (i) items.append(el("span", "obeya-join"));
          const b = button("obeya-stage obeya-s-" + x.k, null, () => emit("list", { kind: "stage", stage: x.k }));
          b.append(el("span", "obeya-dot"), el("span", "obeya-lbl", x.name), el("b", null, String(x.n)));
          b.dataset.obeyaName = x.name;
          b.setAttribute("aria-label", x.name + ", " + x.n);
          items.append(b);
        });
        row.append(lead("tasks", "Tasks"), items);
        host.append(row);
      }
      if (m.releases) {
        const row = el("div", "obeya-dock-row"), items = el("div", "obeya-dock-items");
        for (const r of m.releases) {
          const b = button("obeya-dock-rel", null, () => emit("list", { kind: "release", release: r.slot }));
          b.title = r.title + ": " + r.says;
          b.append(el("b", null, r.title), mini(r.segs), el("span", null, r.done + "/" + r.total));
          items.append(b);
        }
        row.append(lead("milestones", "Milestones"), items);
        host.append(row);
      }
    },
  };
}
