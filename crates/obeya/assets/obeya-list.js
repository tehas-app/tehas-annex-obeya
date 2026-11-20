// The list behind every "View all": any column sorts, a row opens.
import { island } from "./kit/island.js";
import { css, keepFocus } from "./obeya-kit.js";

css("obeya-list");
island("obeya-list", { load: keepFocus("obeya-list", () => import("./obeya-list.render.js")) });
