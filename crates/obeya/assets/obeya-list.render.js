// Draws the list: a table whose column heads sort it; a row opens.
import { el, skeleton } from "./obeya-kit.js";
import { DOWN } from "./obeya-text.js";

/** @param {HTMLElement} host @param {import("./obeya-kit.js").Ctx} ctx */
export function mount(host, { emit }) {
  /** @param {string} id */
  const $ = (id) => /** @type {HTMLElement} */ (host.querySelector("#" + id));
  const title = $("obeya-list-title"), filter = /** @type {HTMLInputElement} */ ($("obeya-list-filter")), body = $("obeya-list-body");
  filter.addEventListener("input", () => emit("filter", { filter: filter.value }));
  $("obeya-list-close").addEventListener("click", () => emit("close"));
  return {
    /** @param {any} m */
    update(m) {
      if (!m.open) return;
      title.replaceChildren(m.title, el("small", null, m.sub));
      if (filter.value !== m.filter) filter.value = m.filter;
      if (m.down) return body.replaceChildren(el("p", "obeya-list-none", DOWN));
      if (!m.ready) return body.replaceChildren(skeleton(8, "obeya-list-skel"));
      if (!m.rows.length) return body.replaceChildren(el("p", "obeya-list-none", "Nothing matches that filter."));
      const table = el("table"), thead = el("thead"), head = el("tr"), tbody = el("tbody");
      for (const c of m.cols) {
        const th = el("th"), b = el("button", null, c.label);
        th.scope = "col";
        if (c.key === m.sort) th.setAttribute("aria-sort", m.dir === "desc" ? "descending" : "ascending");
        b.type = "button";
        b.addEventListener("click", () => emit("sort", { sort: c.key, dir: c.key === m.sort ? (m.dir === "desc" ? "asc" : "desc") : c.dir || "asc" }));
        th.append(b);
        head.append(th);
      }
      thead.append(head);
      for (const r of m.rows) {
        const tr = el("tr");
        tr.tabIndex = 0;
        if (r.current) tr.setAttribute("aria-current", "true");
        r.cells.forEach((/** @type {any} */ v, /** @type {number} */ i) => {
          const td = el("td", m.cols[i].cls || null);
          if (v && v.tag) td.append(el("span", "obeya-tag " + v.cls, v.tag));
          else if (v && v.mark) td.append(v.mark[0], v.mark[1] ? el("mark", null, v.mark[1]) : "", v.mark[2]);
          else td.textContent = String(v);
          tr.append(td);
        });
        const go = () => emit("open", r.open);
        tr.addEventListener("click", go);
        tr.addEventListener("keydown", (e) => { if (e.key === "Enter") go(); });
        tbody.append(tr);
      }
      table.append(thead, tbody);
      body.replaceChildren(table);
    },
  };
}
