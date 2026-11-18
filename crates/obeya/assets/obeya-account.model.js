// The account menu's model. Pure.
import { listed } from "./obeya-side.model.js";

/** @param {import("./obeya-store.js").State} s */
export const model = (s) => ({ login: s.login, chats: listed(s).filter((c) => c.title || c.kind !== "wizard").length, recent: s.recent.length });
