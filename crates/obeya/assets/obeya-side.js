// The side: New chat, Needs you, and the person's chats and recent tickets.
import { island } from "./obeya-kit.js";
import { model } from "./obeya-side.model.js";
import { mount } from "./obeya-side.render.js";

/** @param {Window & typeof globalThis} w @param {import("./obeya-kit.js").Store} store */
export const define = (w, store) => island(w, store, "obeya-side", model, mount);
