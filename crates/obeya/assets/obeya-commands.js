// The Commands view, in the sheet: built in, the person's own, and shared ones.
import { island } from "./obeya-kit.js";
import { model } from "./obeya-commands.model.js";
import { mount } from "./obeya-commands.render.js";

/** @param {Window & typeof globalThis} w @param {import("./obeya-kit.js").Store} store */
export const define = (w, store) => island(w, store, "obeya-commands", model, mount, true);
