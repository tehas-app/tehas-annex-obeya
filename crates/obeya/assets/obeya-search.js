// Search: the factory's tickets and the person's own chats.
import { island } from "./obeya-kit.js";
import { model } from "./obeya-search.model.js";
import { mount } from "./obeya-search.render.js";

/** @param {Window & typeof globalThis} w @param {import("./obeya-kit.js").Store} store */
export const define = (w, store) => island(w, store, "obeya-search", model, mount, true);
