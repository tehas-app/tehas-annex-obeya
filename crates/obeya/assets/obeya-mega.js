// The mega menus: one wide panel under the bar for Tasks, Milestones or the pinned chats.
import { island } from "./kit/island.js";
import { css } from "./obeya-kit.js";

css("obeya-mega");
island("obeya-mega", { load: () => import("./obeya-mega.render.js") });
