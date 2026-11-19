// The list behind every "View all": any column sorts, a row opens.
import { island } from "./obeya-kit.js";
import { model } from "./obeya-list.model.js";
import { mount } from "./obeya-list.render.js";

/** @param {Window & typeof globalThis} w @param {import("./obeya-kit.js").Store} store */
export const define = (w, store) => island(w, store, "obeya-list", model, mount, true);
