// The top bar's menu: Tasks, Milestones and the pinned chats.
import { island } from "./kit/island.js";

island("obeya-topbar", { load: () => import("./obeya-topbar.render.js") });
