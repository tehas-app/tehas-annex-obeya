// The ticket view, in the sheet: its text, progress, actions and comments.
import { island } from "./obeya-kit.js";
import { model } from "./obeya-ticket.model.js";
import { mount } from "./obeya-ticket.render.js";

/** @param {Window & typeof globalThis} w @param {import("./obeya-kit.js").Store} store */
export const define = (w, store) => island(w, store, "obeya-ticket", model, mount, true);
