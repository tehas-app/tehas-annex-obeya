// A row of presses kept to one line: the safe and common ones stay first,
// and those that do not fit move, as stand-ins that press the real ones,
// into "More actions" at the row's end.

/** The order presses take, by industry's kind: the safe and common first. */
export const FIRST = ["hold", "plan", "refine", "top"];
/** Industry's presses of `kinds`, in that order. @template {{ kind: string }} T @param {T[]} xs @param {string[]} kinds @returns {T[]} */
export const ofKinds = (xs, kinds) => kinds.flatMap((k) => xs.filter((a) => a.kind === k));
/** Industry's presses not among the first, the decisive ones last. @template {{ kind: string }} T @param {T[]} xs @returns {T[]} */
export const rest = (xs) => ofKinds(xs, ["release", "start", "retry"]).concat(xs.filter((a) => !FIRST.includes(a.kind) && !["release", "start", "retry"].includes(a.kind)));

let seq = 0;

/** @param {HTMLElement} line @param {number} [tries] frames to wait for it to be in the page: a view may wait on its data first */
export function fitRow(line, tries = 600) {
  // A ref runs while the island still builds the row: start once it stands.
  // Built from a template, the row's document has no window until then.
  if (!line.isConnected) {
    const w = line.ownerDocument.defaultView || globalThis;
    if (tries && w.requestAnimationFrame) w.requestAnimationFrame(() => fitRow(line, tries - 1));
    return;
  }
  if (line.dataset.obeyaFit) return;
  line.dataset.obeyaFit = "1";
  const d = line.ownerDocument, w = /** @type {any} */ (d.defaultView);
  const wrap = d.createElement("span"), more = d.createElement("button"), menu = d.createElement("div");
  wrap.className = "obeya-more";
  more.type = "button";
  more.className = "obeya-btn obeya-more-btn";
  more.textContent = "More actions";
  more.setAttribute("aria-haspopup", "menu");
  menu.className = "obeya-more-menu";
  menu.id = "obeya-more-" + ++seq;
  menu.setAttribute("role", "menu");
  more.setAttribute("aria-controls", menu.id);
  const pop = typeof menu.showPopover === "function";
  if (pop) menu.setAttribute("popover", "");
  else menu.hidden = true;
  wrap.append(more, menu);
  const shut = () => { if (pop) menu.hidePopover(); else menu.hidden = true; };
  const place = () => {
    const r = more.getBoundingClientRect(), up = r.bottom + menu.offsetHeight + 8 > w.innerHeight;
    menu.style.left = Math.max(8, Math.min(r.right - menu.offsetWidth, w.innerWidth - menu.offsetWidth - 8)) + "px";
    menu.style.top = (up ? r.top - menu.offsetHeight - 6 : r.bottom + 6) + "px";
  };
  more.addEventListener("click", () => {
    if (pop) { menu.togglePopover(); if (menu.matches(":popover-open")) place(); }
    else menu.hidden = !menu.hidden;
  });

  /** A stand-in for a press that did not fit. @param {Element} k */
  const standIn = (k) => {
    const sel = k.querySelector("select");
    if (sel) {
      const l = d.createElement("label"), s = /** @type {HTMLSelectElement} */ (sel.cloneNode(true));
      l.className = "obeya-more-rel";
      s.value = sel.value;
      s.addEventListener("change", () => { sel.value = s.value; sel.dispatchEvent(new w.Event("change", { bubbles: true })); shut(); });
      l.append((k.firstChild && k.firstChild.textContent || "Release").trim() + " ", s);
      return l;
    }
    const b = d.createElement("button"), real = /** @type {HTMLButtonElement} */ (k);
    b.type = "button";
    b.className = "obeya-more-item";
    b.setAttribute("role", "menuitem");
    b.textContent = (k.textContent || "").trim();
    b.disabled = !!real.disabled;
    if (real.title) b.title = real.title;
    b.addEventListener("click", () => { shut(); real.click(); });
    return b;
  };

  const watch = new w.MutationObserver(() => fit());
  const on = () => watch.observe(line, { childList: true, subtree: true, attributes: true, attributeFilter: ["disabled", "aria-busy", "hidden"] });
  function fit() {
    watch.disconnect();
    const items = /** @type {HTMLElement[]} */ ([...line.children].filter((k) => k !== wrap));
    for (const k of items) k.classList.remove("obeya-over");
    if (wrap.parentNode !== line || line.lastElementChild !== wrap) line.append(wrap);
    wrap.hidden = false;
    // On a second line: its top below the first line's middle. Presses of
    // different heights sit centred, so their tops differ a little.
    // Read afresh each time: the row moves as it loses a line.
    const over = (/** @type {HTMLElement} */ k) => k.offsetTop > items[0].offsetTop + items[0].offsetHeight / 2;
    let i = items.length;
    if (items.some(over) || (items.length && over(wrap))) {
      while (i > 1 && (items.slice(0, i).some(over) || over(wrap))) items[--i].classList.add("obeya-over");
    }
    const out = items.slice(i);
    wrap.hidden = !out.length;
    menu.replaceChildren(...out.map(standIn));
    if (!out.length) shut();
    watch.takeRecords();
    on();
  }
  if (w.ResizeObserver) new w.ResizeObserver(() => fit()).observe(line);
  // The presses change width, not the row, once the page's fonts arrive.
  if (d.fonts) { d.fonts.ready.then(() => fit()); d.fonts.addEventListener("loadingdone", () => fit()); }
  fit();
}
