// Anchored menus: Tasks or Milestones kept open as a slim band under the bar.
import { island } from "./obeya-kit.js";
import { model } from "./obeya-dock.model.js";
import { mount } from "./obeya-dock.render.js";

/** @param {Window & typeof globalThis} w @param {import("./obeya-kit.js").Store} store */
export const define = (w, store) => island(w, store, "obeya-dock", model, mount, true);
