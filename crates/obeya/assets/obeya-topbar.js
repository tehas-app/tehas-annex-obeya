// The top bar's menu: Tasks, Milestones and the pinned chats.
import { island } from "./obeya-kit.js";
import { model } from "./obeya-topbar.model.js";
import { mount } from "./obeya-topbar.render.js";

/** @param {Window & typeof globalThis} w @param {import("./obeya-kit.js").Store} store */
export const define = (w, store) => island(w, store, "obeya-topbar", model, mount);
