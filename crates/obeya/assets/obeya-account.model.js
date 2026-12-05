// The account menu's model. Pure.
import { listed } from "./obeya-side.model.js";
import { isWizard } from "./obeya-chat-words.js";

/** @param {import("./obeya-types").State} s */
export const model = (s) => ({ login: s.login, chats: listed(s).filter((c) => c.title || !isWizard(c)).length, recent: s.recent.length });
