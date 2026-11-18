// Draws the search box's results. "/" anywhere outside a field focuses it;
// a click outside folds the results.
import { button, el } from "./obeya-kit.js";

/** @param {HTMLElement} host @param {import("./obeya-kit.js").Ctx} ctx */
export function mount(host, { emit }) {
  const doc = host.ownerDocument;
  const q = /** @type {HTMLInputElement} */ (host.querySelector("#obeya-q")), res = /** @type {HTMLElement} */ (host.querySelector("#obeya-results"));
  q.addEventListener("input", () => emit("query", { q: q.value }));
  q.addEventListener("focus", () => emit("unfold"));
  q.addEventListener("keydown", (e) => { if (e.key === "Escape") { q.value = ""; emit("query", { q: "" }); q.blur(); } });
  /** @param {KeyboardEvent} e */
  const slash = (e) => {
    const t = /** @type {HTMLElement} */ (e.target);
    if (e.key !== "/" || e.ctrlKey || e.metaKey || e.altKey || (t.closest && t.closest("input, textarea, dialog"))) return;
    e.preventDefault();
    q.focus();
  };
  /** @param {MouseEvent} e */
  const outside = (e) => { if (!res.hidden && !host.contains(/** @type {Node} */ (e.target))) emit("fold"); };
  doc.addEventListener("keydown", slash);
  doc.addEventListener("click", outside);
  /** @param {string} title @param {any[]} hits @param {string} kind @param {(h: any) => void} go */
  const group = (title, hits, kind, go) => {
    if (!hits.length) return;
    const h = el("div", "obeya-res-head", title);
    h.append(el("span", null, String(hits.length)));
    res.append(h);
    for (const x of hits.slice(0, 7)) {
      const b = button("obeya-hit " + x.cls, null, () => go(x)), w = el("span", "obeya-where"), snip = el("span", "obeya-snip"), t = el("span");
      w.append(el("span", "obeya-dot"), el("b", null, x.where));
      if (x.n) snip.append(el("span", "obeya-num", "#" + x.n));
      t.append(x.snip[0], x.snip[1] ? el("mark", null, x.snip[1]) : "", x.snip[2]);
      snip.append(t);
      if (x.related) snip.append(el("span", "obeya-near-tag", "related"));
      b.append(w, snip);
      res.append(b);
    }
    if (hits.length > 7) res.append(button("obeya-all", "View all " + hits.length, () => emit("list", { in: kind })));
  };
  return {
    /** @param {any} m */
    update(m) {
      if (q.value.trim() !== m.q && doc.activeElement !== q) q.value = m.q;
      res.hidden = !m.open;
      res.replaceChildren();
      if (!m.open) return;
      if (m.searching) return res.append(el("p", "obeya-searching", "Searching…"));
      if (!m.tickets.length && !m.messages.length) return res.append(el("p", "obeya-res-none", "Nothing found for “" + m.q + "”. Try another word."));
      group("Tickets", m.tickets, "tickets", (x) => emit("open-ticket", { n: x.n }));
      group("In your chats", m.messages, "chats", (x) => emit("open-at", { cid: x.cid, seq: x.seq }));
    },
    unmount() { doc.removeEventListener("keydown", slash); doc.removeEventListener("click", outside); },
  };
}
