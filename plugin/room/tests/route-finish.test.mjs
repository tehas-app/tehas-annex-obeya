// The address across views: a reload settles the address the page opened
// at to the form the views write, so what it named that is not known
// drops out, and nothing that follows the address outlives its page. A
// follower stopped, or one whose window is shut, hears no step back or
// forward and no write again, and its window keeps no listener of it. No
// DOM, no clock, no network: the window is the test's own.
import test from "node:test";
import assert from "node:assert/strict";

const route = await import(new URL("../dist/view/route.js", import.meta.url).href);

/** A window of the test's own under base /app, opened at `at`, with its listeners and history steps kept. */
function openWindow(at) {
  const u0 = new URL("http://x/app" + at);
  const location = { pathname: u0.pathname, search: u0.search, hash: u0.hash };
  const steps = { pushed: 0, replaced: 0 };
  const go = (url) => {
    const u = new URL(String(url), "http://x/app/");
    location.pathname = u.pathname;
    location.search = u.search;
    location.hash = u.hash;
  };
  const history = {
    pushState: (_s, _t, url) => ((steps.pushed += 1), go(url)),
    replaceState: (_s, _t, url) => ((steps.replaced += 1), go(url)),
  };
  const listeners = [];
  const w = {
    closed: false,
    location,
    history,
    document: { querySelector: (sel) => (sel === "base" ? { href: "http://x/app/" } : null) },
    addEventListener: (type, fn) => listeners.push({ type, fn }),
    removeEventListener: (type, fn) => {
      const i = listeners.findIndex((l) => l.type === type && l.fn === fn);
      if (i >= 0) listeners.splice(i, 1);
    },
  };
  /** A step back or forward to `to`, as the browser tells it. */
  const step = (to) => {
    go("/app" + to);
    for (const l of [...listeners]) if (l.type === "popstate") l.fn();
  };
  const at_ = () => location.pathname.slice(4) + location.search + location.hash;
  return { w, location, history, steps, listeners, step, at: at_ };
}

test("a reload settles the address it opened at: keys not known drop out, with no step of its own", () => {
  const { w, steps, at } = openWindow("/t/431?view=nothing&x=1");
  const heard = [];
  const stop = route.followRoute(w, (r) => heard.push(route.hrefRoute(r)));
  route.settleRoute(w);
  assert.equal(at(), "/t/431", "the address names what the page shows");
  assert.deepEqual(steps, { pushed: 0, replaced: 1 }, "in place, so back does not land on the unknown keys");
  assert.deepEqual(heard, ["/t/431"], "and the views that follow the address hear it");
  stop();
});

test("a reload of an address already in its form writes nothing and tells no one", () => {
  const { w, steps, at } = openWindow("/?list=tasks&sort=stage&dir=asc");
  const heard = [];
  const stop = route.followRoute(w, (r) => heard.push(r));
  route.settleRoute(w);
  assert.equal(at(), "/?list=tasks&sort=stage&dir=asc");
  assert.deepEqual(steps, { pushed: 0, replaced: 0 });
  assert.equal(heard.length, 0);
  stop();
});

test("a reload settles values the route does not know as it reads them", () => {
  const { w, at } = openWindow("/?view=milestones&plan=yes&list=stage&stage=nowhere&q=%20slow%20");
  route.settleRoute(w);
  assert.equal(at(), "/?view=milestones&q=slow", "a plan not auto and a stage not known drop out, the words are trimmed");
});

test("a follower stopped hears no step back or forward and no write, and the window keeps none of its listeners", () => {
  const { w, location, history, listeners, step } = openWindow("/t/431");
  const heard = [];
  const stop = route.followRoute(w, (r) => heard.push(route.hrefRoute(r)));
  step("/t/455");
  route.writeRoute(history, location, route.parseRoute("/t/456"), "push", "/app");
  assert.deepEqual(heard, ["/t/455", "/t/456"], "while it follows, it hears both");
  stop();
  assert.equal(listeners.length, 0, "stopping takes its listener away");
  step("/t/431");
  route.writeRoute(history, location, route.parseRoute("/t/457"), "push", "/app");
  assert.deepEqual(heard, ["/t/455", "/t/456"], "and nothing reaches it after");
  stop();
});

test("a follower whose window is shut is never called again, and stops itself", () => {
  const { w, location, history, listeners, step } = openWindow("/t/431");
  const heard = [];
  route.followRoute(w, (r) => heard.push(route.hrefRoute(r)));
  w.closed = true;
  step("/t/455");
  assert.equal(heard.length, 0, "a step on a shut window reaches no view of it");
  assert.equal(listeners.length, 0, "and the follower lets go of the window");
});

test("a write on another page stops the followers of a shut one, which are never called", () => {
  const gone = openWindow("/t/431");
  const live = openWindow("/t/431");
  const heard = [];
  route.followRoute(gone.w, (r) => heard.push("gone " + route.hrefRoute(r)));
  const stop = route.followRoute(live.w, (r) => heard.push("live " + route.hrefRoute(r)));
  gone.w.document = null;
  route.writeRoute(live.history, live.location, route.parseRoute("/t/455"), "push", "/app");
  assert.deepEqual(heard, ["live /t/455"]);
  assert.equal(gone.listeners.length, 0, "the shut page keeps no listener");
  stop();
});

test("a reload on a shut window writes nothing and throws nothing", () => {
  const { w, steps } = openWindow("/t/431?x=1");
  w.closed = true;
  assert.doesNotThrow(() => route.settleRoute(w));
  assert.deepEqual(steps, { pushed: 0, replaced: 0 });
});

test("a follower that stops another while a write is told keeps the stopped one from being called", () => {
  const { w, location, history } = openWindow("/t/431");
  const heard = [];
  let stopB = () => {};
  const stopA = route.followRoute(w, () => {
    heard.push("a");
    stopB();
  });
  stopB = route.followRoute(w, () => heard.push("b"));
  route.writeRoute(history, location, route.parseRoute("/t/455"), "push", "/app");
  assert.deepEqual(heard, ["a"]);
  stopA();
});
