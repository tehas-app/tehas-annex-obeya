// The chat in view: its header, the ticket's progress and the lines.
import { island } from "./obeya-kit.js";
import { model } from "./obeya-chat.model.js";
import { mount } from "./obeya-chat.render.js";

/** @param {Window & typeof globalThis} w @param {import("./obeya-kit.js").Store} store */
export const define = (w, store) => island(w, store, "obeya-chat", model, mount);
