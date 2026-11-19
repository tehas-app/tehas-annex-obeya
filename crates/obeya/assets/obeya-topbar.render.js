// Draws the top bar's three buttons; each opens its mega menu.
import { html } from "./kit/vendor/solid.js";
import { view } from "./kit/parts.js";
import { ICON, Mini, icon, useModel } from "./obeya-parts.render.js";
import { STAGES, minor } from "./obeya-text.js";
import { model } from "./obeya-topbar.model.js";

export const mount = view((props, ctx) => {
  const m = useModel(model, props);
  // A press from the keyboard (no pointer, so no click count) takes focus into the menu.
  /** @param {string} which */
  const menu = (which) => (/** @type {MouseEvent} */ e) => { e.stopPropagation(); ctx.emit("menu", { which, key: e.detail === 0 }); };
  /** @param {string} k */
  const open = (k) => () => String(m().mega === k);
  // On a phone the icon stands for the word.
  return html`<button class="obeya-nav-btn" id="obeya-tasks-btn" type="button" aria-controls="obeya-mega" aria-expanded=${open("tasks")} onClick=${menu("tasks")}
      aria-label=${() => (m().read ? "Tasks, " + m().open + " open" : "Tasks, cannot read the factory now")}>${icon(ICON.tasks)}<span class="obeya-nl">Tasks</span><${Mini}
      segs=${() => STAGES.map(([k], i) => ["obeya-s-" + k, m().counts[i]])} /><span class="obeya-total">${() => (m().read ? String(m().open) : "–")}</span><span class="obeya-caret">▾</span></button>
    <button class="obeya-nav-btn" id="obeya-milestones" type="button" aria-controls="obeya-mega" aria-expanded=${open("milestones")} onClick=${menu("milestones")}
      title=${() => (m().live ? "Live now: " + m().live + ". " : "") + (m().current ? "Working on " + m().current + ": " + m().segs : "")}
      aria-label=${() => "Milestones. Live: " + (m().live || "not read yet")}><span class="obeya-nl">Milestones</span><span class="obeya-live-tag"><i></i><span class="obeya-lt-word">Live </span>${() => (m().live ? minor(m().live) : "–")}</span><span class="obeya-caret">▾</span></button>
    <button class=${() => "obeya-nav-btn" + (m().news ? " obeya-news" : "")} id="obeya-pins-btn" type="button" aria-controls="obeya-mega" aria-expanded=${open("pins")} onClick=${menu("pins")}
      aria-label=${() => "Pinned chats, " + m().pins + (m().news ? ", with news" : "")}>${icon(ICON.pin)}<span class="obeya-nl">Pinned chats</span><span class="obeya-total">${() => String(m().pins)}</span><span class="obeya-caret">▾</span></button>`;
});
