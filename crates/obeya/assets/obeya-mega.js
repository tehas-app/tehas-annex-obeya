// The mega menus: one wide panel under the bar for Tasks, Milestones or the pinned chats.
import { island } from "./obeya-kit.js";
import { model } from "./obeya-mega.model.js";
import { mount } from "./obeya-mega.render.js";

/** @param {Window & typeof globalThis} w @param {import("./obeya-kit.js").Store} store */
export const define = (w, store) => island(w, store, "obeya-mega", model, mount, true);
