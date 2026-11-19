// The account menu: who is signed in, Commands, clearing one's history, signing out.
import { island } from "./kit/island.js";
import { css } from "./obeya-kit.js";

css("obeya-account");
island("obeya-account", { load: () => import("./obeya-account.render.js") });
