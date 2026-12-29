// The oracle's settings for the room plugin's prototype (std4 R15). Paths
// are relative to this file. The kit reads it before anything runs and
// stops on a missing or malformed key.

// What the page now running has had copied: the prototype's copy presses
// write the selected field through document.execCommand, which jsdom has
// not. The stand-in records it here, once per page run: a goto or a
// reload keeps the list, as the old driver's page did.
let copiedPage = null;

export default {
  // The prototype, served without a build, and the scenarios run on it.
  prototype: "../index.html",
  scenarios: "./scenarios.js",
  // Plain http, as the workshop is served on the tailnet, so copying takes
  // the selected field's path rather than the clipboard API.
  prototypeBase: "http://192.168.42.155:8765/",
  // The prototype draws the list of chats and the side while it loads them.
  busy: ".obeya-skel-wrap",
  // How the prototype's address names a sample world (`p.goto(route, name)`).
  sample: (name) => "?sample=" + name,
  // The browser stand-ins the kit's own do not cover: copying, which the
  // prototype does through document.execCommand on a read-only field.
  standIns: (w) => {
    w.document.execCommand = (cmd) => {
      const f = w.document.querySelector("textarea.obeya-copy-field[readonly]");
      if (cmd === "copy" && f && copiedPage) copiedPage.push(f.value);
      return cmd === "copy";
    };
  },
  // Obeya's own page members, after the kit's waits. They act on the one
  // chat box the prototype has, its search field, and its copies.
  methods: (p) => {
    const copied = [];
    copiedPage = copied;
    return {
      copied,
      // The person's message, sent from the box once the page is quiet.
      async say(text) {
        await p.quiet();
        p.d.getElementById("obeya-box").value = text;
        p.d.getElementById("obeya-compose").dispatchEvent(new p.w.Event("submit", { cancelable: true }));
      },
      // Types into the box, as for autocomplete: not the kit's typing into
      // a field named by a selector, which the built page's members share.
      type(text) {
        const b = p.d.getElementById("obeya-box");
        b.value = text; b.setSelectionRange(text.length, text.length);
        b.dispatchEvent(new p.w.Event("input"));
      },
      // The helper's answer to the person's last message that includes
      // `text`: the last bot message once one follows that message and the
      // helper has stopped thinking.
      reply: (text) => p.until(() => {
        const me = p.all(".obeya-msg.obeya-me").filter((m) => m.textContent.includes(text)).pop();
        const bots = p.all(".obeya-say.obeya-bot");
        const after = me && bots.filter((b) => me.compareDocumentPosition(b) & 4 /* follows */);
        const thinking = p.d.getElementById("obeya-thinking");
        if (!after || !after.length || (thinking && !thinking.hidden)) return null;
        const last = after[after.length - 1];
        return last.querySelector(".obeya-msg") || last;
      }),
      // Searches for `word` and resolves with the hits once the results for
      // it are drawn: "Searching…" shows while the words settle.
      async search(word) {
        const q = p.d.getElementById("obeya-q");
        q.value = word; q.dispatchEvent(new p.w.Event("input"));
        // The page draws "Searching…" first; results drawn before it are the last words'.
        await p.until(() => p.d.getElementById("obeya-results").querySelector(".obeya-searching"));
        await p.until(() => {
          const res = p.d.getElementById("obeya-results");
          return !res.hidden && res.childElementCount > 0 && !res.querySelector(".obeya-searching");
        });
        return p.all("#obeya-results .obeya-hit");
      },
    };
  },
  // The built target: dist/view/ (from `npm run build` in plugin/room)
  // served under /app by built/serve.mjs, the view played under fake F2
  // FakeRelayHost (built/page.mjs). The view asks its annex through the
  // port's `request` (the U1 half of the relay), so the built run needs
  // the sample program too: built/serve.mjs starts
  // `tehas-obeya serve --fixture` from OBEYA_BIN and proxies /api and
  // /fixture to it. The relay's second half carries `subscribe` to the
  // annex's live stream (P6), which `live` below names.
  built: {
    base: "/app",
    fixture: {
      command: "node",
      args: ["./built/serve.mjs"],
      ready: /the fixture serves (http:\/\/127\.0\.0\.1:[0-9]+)\//,
      // The kit starts the fixture from this very process: naming it lets
      // the fixture end when the run is killed outright, even while the
      // fixture is still booting (built/serve.mjs).
      env: { OBEYA_SERVE_PARENT: String(process.pid) },
    },
    page: {
      module: "./built/page.mjs",
      export: "Page",
      start: (Page, o) => Page.start(o),
    },
    // The sample worlds, named as the fixture's ResetAsk reads them, as
    // the 1.x built driver mapped them. A name the map does not know
    // leaves the default world. REACH is the prototype's stream fact
    // (index.html, the reach of the live line): the reset that loses the
    // stream waits the reach out.
    reset: {
      path: "/fixture/reset",
      body: (sample) => {
        const REACH = { backoff: 1000, out: 10000 };
        const worlds = {
          "no-releases": { releases: "none" },
          "first-sign-in": { person: "first-sign-in" },
          "presses-unread": { presses: "unread" },
          rolling: { roll: "prepare" },
          rolled: { roll: "prepared" },
          plugin: { skills: "plugin" },
          blueprint: { blueprint: "on" },
          "blueprint-stale": { blueprint: "stale" },
          debug: { experimental: "on" },
          "debug-nofile": { experimental: "on", report: "none" },
          "labels-only": { kept: "labels" },
          "search-unread": { search: "unread" },
          "changes-unread": { changes: "unread" },
          "left-out": { tickets: "left-out" },
          "stream-lost": { lost: REACH.out },
          "releases-unread": { releases: "unread" },
          "board-refused": { board: "refused" },
          "comment-lost": { comment: "lost" },
        };
        const world = worlds[sample];
        return world === undefined ? undefined : JSON.stringify(world);
      },
    },
    // The live stream (P6): the fake host's relay opens the annex's
    // stream for the view's `subscribe` (built/relay.mjs) on the driver's
    // fetch, asking for server-sent events at the annex's live address.
    // It stays open for good, so it is never a call still out.
    live: (url, accept) => accept.includes("text/event-stream") || /\/api\/f\/[^/]+\/live$/.test(new URL(url).pathname),
  },
};
