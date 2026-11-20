// Starts the page in a browser. The window and the document are passed in,
// so the oracle can start the same page in Node against a jsdom document;
// its requests are the tehas kit's, made with the window's fetch.
import { ObeyaPage } from "./obeya-page.js";

ObeyaPage.start({ window, document });
