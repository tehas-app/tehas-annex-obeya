// Search: the factory's tickets and the person's own chats.
import { island } from "./kit/island.js";
import { css } from "./obeya-kit.js";

css("obeya-search");
island("obeya-search", { load: () => import("./obeya-search.render.js") });
