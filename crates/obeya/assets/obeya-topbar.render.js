// Draws the top bar's three buttons; each opens its mega menu.
import { el, icon, mini, ICON } from "./obeya-kit.js";
import { STAGES, minor } from "./obeya-text.js";

/** @param {HTMLElement} host @param {import("./obeya-kit.js").Ctx} ctx */
export function mount(host, ctx) {
  /** @param {string} id @param {string} which */
  const btn = (id, which) => {
    const b = /** @type {HTMLButtonElement} */ (host.querySelector("#" + id));
    // A press from the keyboard (no pointer, so no click count) takes focus into the menu.
    b.addEventListener("click", (e) => { e.stopPropagation(); ctx.emit("menu", { which, key: e.detail === 0 }); });
    return b;
  };
  const tasks = btn("obeya-tasks-btn", "tasks"), ms = btn("obeya-milestones", "milestones"), pins = btn("obeya-pins-btn", "pins");
  return {
    /** @param {ReturnType<typeof import("./obeya-topbar.model.js").model>} m */
    update(m) {
      // On a phone the icon stands for the word.
      tasks.replaceChildren();
      icon(tasks, ICON.tasks).append(el("span", "obeya-nl", "Tasks"), mini(STAGES.map(([k], i) => ["obeya-s-" + k, m.counts[i]])), el("span", "obeya-total", m.read ? String(m.open) : "–"), el("span", "obeya-caret", "▾"));
      tasks.setAttribute("aria-label", m.read ? "Tasks, " + m.open + " open" : "Tasks, cannot read the factory now");
      const live = el("span", "obeya-live-tag");
      live.append(el("i"), el("span", "obeya-lt-word", "Live "), m.live ? minor(m.live) : "–");
      ms.replaceChildren(el("span", "obeya-nl", "Milestones"), live, el("span", "obeya-caret", "▾"));
      ms.title = (m.live ? "Live now: " + m.live + ". " : "") + (m.current ? "Working on " + m.current + ": " + m.segs : "");
      ms.setAttribute("aria-label", "Milestones. Live: " + (m.live || "not read yet"));
      pins.replaceChildren();
      icon(pins, ICON.pin).append(el("span", "obeya-nl", "Pinned chats"), el("span", "obeya-total", String(m.pins)), el("span", "obeya-caret", "▾"));
      pins.classList.toggle("obeya-news", m.news);
      pins.setAttribute("aria-label", "Pinned chats, " + m.pins + (m.news ? ", with news" : ""));
      for (const [b, k] of /** @type {[HTMLElement, string][]} */ ([[tasks, "tasks"], [ms, "milestones"], [pins, "pins"]])) b.setAttribute("aria-expanded", String(m.mega === k));
    },
  };
}
