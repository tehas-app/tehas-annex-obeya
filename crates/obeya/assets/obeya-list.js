// The list behind every "View all": any column sorts, a row opens.
import { island } from "./kit/island.js";
import { css } from "./obeya-kit.js";

css("obeya-list");
island("obeya-list", { load: () => import("./obeya-list.render.js") });
