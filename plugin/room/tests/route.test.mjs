// The route, read the way the page is opened: under the kit's built driver
// and industry's shell the page sits at a path under its base, with its
// query and hash (route.ts); once the page has written a route it is the
// frame's own hash, as ruled. The rooms address, the prototype's /r/<rid>,
// reads as a room. No DOM, no clock, no network: the location is the
// test's own.
import test from "node:test";
import assert from "node:assert/strict";

const route = await import(new URL("../dist/view/route.js", import.meta.url).href);

/** A location of the test's own, as a browser would hand it. */
const loc = (pathname, search = "", hash = "") => ({ pathname, search, hash, href: "http://x" + pathname + search + hash });

test("a page opened under its base reads route, query and hash from the address", () => {
  const r = route.routeFromLocation(loc("/app/t/431", "?view=ticket", "#m-3"), "/app");
  assert.deepEqual(r.chat, { n: 431 }, "the ticket's number rides the path");
  assert.equal(r.view, "ticket", "the view rides the query");
  assert.equal(r.m, 3, "the line rides the hash");
});

test("the plain address under the base is the new chat", () => {
  const r = route.routeFromLocation(loc("/app/"), "/app");
  assert.equal(r.chat, null);
});

test("a query survives whole: words, a list, and one key only once", () => {
  const r = route.routeFromLocation(loc("/app/", "?list=stage&stage=build&q=a+b"), "/app");
  assert.deepEqual(r.list, { kind: "stage", stage: "build" });
  assert.equal(r.q, "a b", "the plus stands for a space, as the prototype's reader has it");
});

test("the idea stage is a stage the address keeps, as the annex sends it", () => {
  const r = route.routeFromLocation(loc("/app/", "?list=stage&stage=idea"), "/app");
  assert.deepEqual(r.list, { kind: "stage", stage: "idea" });
  assert.equal(route.hrefRoute(r), "/?list=stage&stage=idea", "and the address writes back the same");
});

test("a room's address reads as a room, as the prototype's does", () => {
  const r = route.routeFromLocation(loc("/app/r/r7"), "/app");
  assert.deepEqual(r.chat, { rid: "r7" });
  assert.equal(route.hrefRoute(r), "/r/r7", "and the address writes back the same");
});

test("once the page has written a hash route, the hash is the route", () => {
  const r = route.routeFromLocation(loc("/app/", "", "#/c/abc123?view=ticket"), "/app");
  assert.deepEqual(r.chat, { cid: "abc123" });
  assert.equal(r.view, "ticket");
});

test("with no base the hash alone is the route, and the file's own path is the front", () => {
  // As the shell frames the room: the path is the file's, under the version.
  const file = "/_v/2.1.0/plugin/room/dist/view/index.html";
  assert.deepEqual(route.routeFromLocation(loc(file)), route.parseRoute("/"), "no hash: the front, never an unknown chat");
  assert.deepEqual(route.routeFromLocation(loc(file, "?view=ticket", "#m-3")), route.parseRoute("/"), "nor does the file's query or a plain hash name a place");
  const t = route.routeFromLocation(loc(file, "", "#/t/431?view=ticket"));
  assert.deepEqual([t.chat, t.view], [{ n: 431 }, "ticket"]);
  const m = route.routeFromLocation(loc(file, "", "#/?view=milestones"));
  assert.deepEqual([m.chat, m.view], [null, "milestones"]);
});

test("an address outside the base reads as no known chat, never as a guess", () => {
  const r = route.routeFromLocation(loc("/elsewhere/x"), "/app");
  assert.deepEqual(r.chat, { cid: "" }, "an unknown address names no chat");
});

test("a base cuts a pathname only at its own boundary, never a name that starts alike", () => {
  const r = route.routeFromLocation(loc("/apple/t/431"), "/app");
  assert.deepEqual(r.chat, { cid: "" }, "the folder /apple is not the folder /app with a le left over");
  const at = route.routeFromLocation(loc("/app/t/431"), "/app");
  assert.deepEqual(at.chat, { n: 431 }, "the page's own folder still cuts");
  const sib = route.routeFromLocation(loc("/c/abc"), "/c/ab");
  assert.deepEqual(sib.chat, { cid: "abc" }, "a cut into a name that starts like the base leaves no whole address behind: the address still names its own chat");
});

test("the base is the folder the page sits in, never a file name", () => {
  const baseFor = (href) => route.baseOf({ querySelector: () => ({ href }) });
  assert.equal(baseFor("http://x/app/"), "/app", "a folder base keeps its folder");
  assert.equal(baseFor("http://x/app/index.html"), "/app", "a base that ends in a file name drops the file");
  assert.equal(baseFor("http://x/app//"), "/app", "a doubled slash at the end is still the folder's end");
  assert.equal(baseFor("http://x/"), "", "the root is no folder of its own");
});

// The kit's drivers, read from the oracle's own sources and replayed on
// a location of the test's own: what p.route() says on each target
// (kit/driver-built.js and kit/driver-prototype.js, byte for byte).
const builtRoute = (l, base) => {
  const at = l.pathname.startsWith(base) ? l.pathname.slice(base.length) : l.pathname;
  return (at || "/") + l.search + l.hash;
};
const protoRoute = (l) => (l.hash.startsWith("#/") ? l.hash.slice(1) : "/");

/**
 * A page of the test's own: a location and a history that writes it the
 * way a browser does, resolving the address against the page's own
 * (serve.mjs serves the built page under its base, the prototype at its
 * root). `at` is where the driver opened it, as p.goto(r) does.
 */
function openPage(base, at = "/") {
  const href = "http://x" + (base ? base : "") + (at === "/" ? "/" : at);
  const at0 = new URL(href);
  const location = { pathname: at0.pathname, search: at0.search, hash: at0.hash };
  const write = (_state, _title, url) => {
    const u = new URL(String(url), href);
    location.pathname = u.pathname;
    location.search = u.search;
    location.hash = u.hash;
  };
  return { location, history: { pushState: write, replaceState: write } };
}

// The addresses the scenarios check with p.route(), on both targets.
for (const text of ["/", "/t/455", "/?view=milestones", "/r/r7"]) {
  test(`a view write of ${text} gives the built driver the address it reads, under the base`, () => {
    const { location, history } = openPage("/app", "/t/431");
    assert.equal(builtRoute(location, "/app"), "/t/431", "the driver's own goto reads back the same");
    route.writeRoute(history, location, route.parseRoute(text), "push", "/app");
    assert.equal(builtRoute(location, "/app"), text, "the address the built driver reads is the route");
    assert.deepEqual(route.routeFromLocation(location, "/app"), route.parseRoute(text), "and the view reads it back the same");
  });

  test(`the same write of ${text} gives the prototype driver the route it reads`, () => {
    const { location, history } = openPage("");
    route.writeRoute(history, location, route.parseRoute(text), "push");
    assert.equal(protoRoute(location), text, "on a base of none the frame's own hash is the route, as the prototype has it");
  });
}

// An address can reach the page uncanonical (a goto to an unknown query,
// a trailing slash, a legacy hash under the base). A write then settles
// it: what the built driver's route() says and what the view reads back
// must name one view, the one the write drew.
test("a write settles an address that is not in canonical form", () => {
  for (const [at, text] of [["/t/431?view=bogus", "/t/431"], ["/t/431/", "/t/431"], ["/#/t/455", "/t/455"]]) {
    const { location, history } = openPage("/app", at);
    route.writeRoute(history, location, route.parseRoute(text), "push", "/app");
    assert.equal(builtRoute(location, "/app"), text, `${at} settles to the canonical address the driver reads`);
    assert.deepEqual(route.routeFromLocation(location, "/app"), route.parseRoute(text), "and the view reads the same route back");
  }
});

test("a replace writes the address without a step of its own", () => {
  const { location, history } = openPage("/app", "/t/431");
  route.writeRoute(history, location, route.parseRoute("/t/455?view=milestones"), "replace", "/app");
  assert.equal(builtRoute(location, "/app"), "/t/455?view=milestones");
  assert.deepEqual(route.routeFromLocation(location, "/app"), route.parseRoute("/t/455?view=milestones"));
});

test("back hands the callback the route the page sits at, base and all", () => {
  const { location, history } = openPage("/app", "/t/431");
  const seen = [];
  const listeners = [];
  const w = {
    location,
    document: { querySelector: (sel) => (sel === "base" ? { href: "http://x/app/" } : null) },
    addEventListener: (_t, fn) => listeners.push(fn),
    removeEventListener: (_t, fn) => {
      const i = listeners.indexOf(fn);
      if (i >= 0) listeners.splice(i, 1);
    },
  };
  const stop = route.followRoute(w, (r) => seen.push(r));
  route.writeRoute(history, location, route.parseRoute("/t/455"), "push", "/app");
  const stepTo = (at) => {
    const u = new URL("http://x" + at);
    location.pathname = u.pathname;
    location.search = u.search;
    location.hash = u.hash;
    for (const fn of [...listeners]) fn();
  };
  stepTo("/app/t/455");
  assert.deepEqual(seen[seen.length - 1].chat, { n: 455 }, "a step to a written address names its ticket");
  stepTo("/app/t/431"); // the back button returns to the entry the driver opened
  assert.deepEqual(seen[seen.length - 1].chat, { n: 431 }, "the entry address reads as its ticket, not as an unknown chat");
  stop();
  assert.equal(listeners.length, 0, "the way to stop stops the hearing");
});

/** A page of openPage's, with a count of the steps its history pushed. */
function countedPage(base, at = "/") {
  const page = openPage(base, at);
  const steps = { pushed: 0 };
  const push = page.history.pushState;
  page.history.pushState = (...a) => {
    steps.pushed += 1;
    push(...a);
  };
  return { ...page, steps };
}

// Ids are the program's, not the view's: one may hold a slash, dots, a
// query or hash mark, a percent sign, a space or letters past ASCII. The
// address must carry each as one path segment under the base, so it can
// never climb out of the view's folder, and read back as the same id.
const ODD_IDS = ["a/b", "a/../b", "../../etc", "x?view=ticket", "x#m-3", "50%", "%2F", "a b", "pää", "名前", "..x"];

for (const kind of ["cid", "rid"]) {
  test(`a ${kind} that needs encoding stays under the base and reads back the same`, () => {
    for (const id of ODD_IDS) {
      const r = route.parseRoute("/");
      r.chat = { [kind]: id };
      const { location, history } = openPage("/app", "/t/431");
      route.writeRoute(history, location, r, "push", "/app");
      assert.ok(location.pathname.startsWith("/app/"), `${JSON.stringify(id)} stays under the base: ${location.pathname}`);
      assert.equal(location.search, "", `${JSON.stringify(id)} adds no query of its own`);
      assert.equal(location.hash, "", `${JSON.stringify(id)} adds no hash of its own`);
      assert.deepEqual(route.routeFromLocation(location, "/app").chat, { [kind]: id }, `${JSON.stringify(id)} reads back as itself`);
      assert.deepEqual(route.parseRoute(route.hrefRoute(r)).chat, { [kind]: id }, `${JSON.stringify(id)} round trips through the text`);
      const bare = openPage("");
      route.writeRoute(bare.history, bare.location, r, "push");
      assert.deepEqual(route.routeFromLocation(bare.location).chat, { [kind]: id }, `${JSON.stringify(id)} reads back from the frame's hash`);
    }
  });
}

test("an id of dots alone names no chat and never leaves the base", () => {
  // A path segment of "." or ".." (or their percent forms) is the parent
  // or the folder itself to every URL parser, so no address can carry it
  // as an id: the write names no known chat instead of a climb.
  for (const id of [".", ".."]) {
    const r = route.parseRoute("/");
    r.chat = { cid: id };
    const { location, history } = openPage("/app", "/t/431");
    route.writeRoute(history, location, r, "push", "/app");
    assert.ok(location.pathname.startsWith("/app/"), `${id} stays under the base: ${location.pathname}`);
    assert.deepEqual(route.routeFromLocation(location, "/app").chat, { cid: "" }, `${id} reads as no known chat`);
  }
});

test("a repeated press of a row whose id needs encoding adds no history step", () => {
  for (const id of ODD_IDS) {
    for (const base of ["/app", ""]) {
      const r = route.parseRoute("/");
      r.chat = { cid: id };
      const { location, history, steps } = countedPage(base, "/t/431");
      route.writeRoute(history, location, r, "push", base);
      route.writeRoute(history, location, r, "push", base);
      assert.equal(steps.pushed, 1, `${JSON.stringify(id)} under ${JSON.stringify(base)}: the second press is the address on screen`);
    }
  }
});

test("with no base, a write of the new chat on the hashless entry is no step", () => {
  // The prototype opens at its plain address, no hash at all: that is the
  // route "/" already, so writing it adds nothing to the history.
  const { location, history, steps } = countedPage("");
  assert.equal(location.hash, "", "the entry has no hash");
  route.writeRoute(history, location, route.parseRoute("/"), "push");
  assert.equal(steps.pushed, 0, "the entry already names the new chat");
  assert.equal(location.hash, "", "and the address is left as it was");
  route.writeRoute(history, location, route.parseRoute("/t/455"), "push");
  assert.equal(steps.pushed, 1, "a write of another route is a step");
});
