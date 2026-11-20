// The side: New chat, Needs you, and the person's chats and recent tickets.
import { island } from "./kit/island.js";

island("obeya-side", { load: () => import("./obeya-side.render.js") });
