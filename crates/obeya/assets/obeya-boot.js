// Starts the page in a browser. Everything it needs is passed in, so the
// oracle can start the same page in Node against a jsdom document.
import { ObeyaPage } from "./obeya-page.js";

ObeyaPage.start({ window, document, fetch: window.fetch.bind(window) });
