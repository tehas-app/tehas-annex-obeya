// Addresses (the prototype's, 6214 to 6364): the address always names the
// view on screen, so a copied link, a reload or the back button lands on
// the same view. The room is the page inside the shell's frame (decision
// D46): the kit's built driver and industry's shell open and read pages
// at a path under the page's base, /t/431?view=ticket#m-3 under /app, and
// a page that names no base (the prototype's own address, and the room in
// the shell's frame) keeps the frame's own hash, #/c/<cid>?..., as the
// route: the shell opens the room at a ticket by the hash it puts on the
// frame's address (decision D52). writeRoute writes the
// form the page's own base calls for, and routeFromLocation reads both
// back, so a goto and a write and a read agree on either target.
// parseRoute and hrefRoute are pure and read and write that route,
// nothing else; the location glue sits beside them. The address is heard
// one way: followRoute follows it, on a back or forward step and on a
// write of the view's own alike, so a unit that follows the route never
// misses a write and none of them needs to edit this file for that.
// settleRoute is the reload's half: the address a page opens at is
// written back in its canonical form, so what it named that is not known
// drops out, as the prototype's applyRoute does. Nothing here outlives
// its page: a follower stops when it is stopped, and one whose window is
// shut stops itself and is never called again.

import type { ChatRef, Route } from "./types.js";

const VIEWS = ["ticket", "milestones", "commands"];
const LIST_KINDS = ["chats", "recent", "needs", "tasks", "stage", "release", "search"];
const STAGE_IDS = ["idea", "queue", "plan", "build", "review", "stop", "ship", "other"];
const RELEASE_WORDS = ["current", "next", "backlog", "all"];

/**
 * An id as one path segment of the address: percent encoded whole, so a
 * slash, a query or hash mark, a percent sign, a space or a letter past
 * ASCII stays inside its segment and the address never leaves the base.
 * A segment of dots alone is the folder or its parent to every URL
 * parser, whatever its encoding, so no address can carry such an id: it
 * is written as no id at all, the unknown chat. @param {string} id
 */
function segmentOf(id: string): string {
  return /^\.{1,2}$/.test(id) ? "" : encodeURIComponent(id);
}

/** The id a path segment names, "" when it is no well formed one. @param {string} s */
function idOf(s: string): string {
  let id = "";
  try {
    id = decodeURIComponent(s);
  } catch {
    return "";
  }
  return /^\.{1,2}$/.test(id) ? "" : id;
}

/** The route a text names, or the plain new chat when it names none. @param {string} text */
export function parseRoute(text: string): Route {
  const r: Route = { chat: null, view: null, plan: false, list: null, q: "", m: null };
  let rest = String(text || "");
  const hash = rest.indexOf("#");
  if (hash >= 0) {
    const m = rest.slice(hash + 1).match(/^m-([1-9]\d{0,8})$/);
    if (m) r.m = Number(m[1]);
    rest = rest.slice(0, hash);
  }
  const ask = rest.indexOf("?");
  const path = ask >= 0 ? rest.slice(0, ask) : rest;
  const query = ask >= 0 ? rest.slice(ask + 1) : "";
  let pm: RegExpMatchArray | null;
  if (path === "" || path === "/") r.chat = null;
  else if ((pm = path.match(/^\/c\/([^/]+)\/?$/))) r.chat = { cid: idOf(pm[1] ?? "") };
  else if ((pm = path.match(/^\/t\/([1-9]\d{0,8})\/?$/))) r.chat = { n: Number(pm[1]) };
  else if ((pm = path.match(/^\/r\/([^/]+)\/?$/))) r.chat = { rid: idOf(pm[1] ?? "") };
  else r.chat = { cid: "" };
  const p: Record<string, string> = {};
  for (const part of query.split("&")) {
    if (!part) continue;
    const eq = part.indexOf("=");
    const k = eq < 0 ? part : part.slice(0, eq);
    let v = eq < 0 ? "" : part.slice(eq + 1);
    try {
      v = decodeURIComponent(v.replace(/\+/g, " "));
    } catch {
      v = "";
    }
    if (!(k in p)) p[k] = v;
  }
  if (VIEWS.includes(p.view as string)) r.view = p.view as Route["view"];
  if (r.view === "milestones" && p.plan === "auto") r.plan = true;
  if (p.list !== undefined && LIST_KINDS.includes(p.list)) {
    const l: NonNullable<Route["list"]> = { kind: p.list };
    if (l.kind === "stage") l.stage = p.stage !== undefined && STAGE_IDS.includes(p.stage) ? p.stage : null;
    if (l.kind === "release") l.release = p.release !== undefined && RELEASE_WORDS.includes(p.release) ? p.release : "all";
    if (l.kind === "search") l.in = p.in === "tickets" ? "tickets" : "chats";
    if (p.sort !== undefined && /^[a-z]{1,20}$/.test(p.sort)) l.sort = p.sort;
    if (p.dir === "asc" || p.dir === "desc") l.dir = p.dir;
    if (p.filter) l.filter = p.filter.slice(0, 200);
    if (!(l.kind === "stage" && !l.stage) && !(l.kind === "search" && !(p.q || "").trim())) r.list = l;
  }
  r.q = (p.q || "").trim().slice(0, 200);
  return r;
}

/**
 * The address text a route writes, each id percent encoded as its own
 * path segment (segmentOf), so parseRoute reads the same route back.
 * @param {Route} r
 */
export function hrefRoute(r: Route): string {
  const c = r.chat;
  const path = !c ? "/" : c.n ? "/t/" + c.n : c.rid != null ? "/r/" + segmentOf(c.rid) : "/c/" + segmentOf(c.cid ?? "");
  const qs: string[] = [];
  const put = (k: string, v: string | null | undefined): void => {
    if (v != null && v !== "") qs.push(k + "=" + encodeURIComponent(v));
  };
  put("view", r.view);
  if (r.view === "milestones" && r.plan) put("plan", "auto");
  if (r.list) {
    put("list", r.list.kind);
    put("stage", r.list.stage);
    put("release", r.list.release);
    put("in", r.list.in);
    put("sort", r.list.sort);
    put("dir", r.list.dir);
    put("filter", r.list.filter);
  }
  put("q", r.q);
  return path + (qs.length ? "?" + qs.join("&") : "") + (r.m ? "#m-" + r.m : "");
}

/**
 * The folder the page's addresses sit under, from the `<base>` the serving
 * side sets ("" when the page names none, as the prototype's own address
 * is its hash then). @param {Document} d
 */
export function baseOf(d: Document): string {
  const b = d.querySelector("base");
  if (!b || !b.href) return "";
  try {
    // The base names a folder when it ends in a slash and a file when it
    // does not; a file's own name is no part of the folder under it.
    const p = new URL(b.href).pathname;
    const dir = p.endsWith("/") ? p : p.slice(0, p.lastIndexOf("/") + 1);
    return dir.replace(/\/+$/, "");
  } catch {
    return "";
  }
}

/**
 * The address of a route on a page whose base is `base` ("" when it names
 * none), as a link and the history take it: a page with no base keeps the
 * route in its hash. @param {string} base @param {Route} r
 */
export const addressOf = (base: string, r: Route): string => (base || "#") + hrefRoute(r);

/** The address of a chat, or of the room's front for null, with nothing over it, for a link in `d`. @param {Document} d @param {ChatRef | null} chat */
export const chatAddress = (d: Document, chat: ChatRef | null): string => addressOf(baseOf(d), { chat, view: null, plan: false, list: null, q: "", m: null });

/**
 * The location's route, read the way the page is opened: under the kit's
 * built driver and industry's shell alike the page sits at a path under
 * its base, route and query and hash and all, as the prototype's address
 * is its hash. Once the page has written a hash route, that is the route.
 * With no base the path names the page's file and never a route, so with
 * no hash route either the room opens at its front.
 * @param {Location} location @param {string} [base]
 */
export function routeFromLocation(location: Location, base = ""): Route {
  if (location.hash.startsWith("#/")) return parseRoute(location.hash.slice(1));
  if (!base) return parseRoute("/");
  const under = (location.pathname === base || location.pathname.startsWith(base + "/"));
  const path = under ? location.pathname.slice(base.length) : location.pathname;
  return parseRoute((path || "/") + location.search + location.hash);
}

/** A follower of the address: the location it reads, the window it is in, how it hears and stops. */
interface Follower {
  at: Location;
  w: Window;
  hear: () => void;
  stop: () => void;
}

/**
 * The followers of the address, each by the location it reads. A write
 * calls the followers of its own location the same way a back or forward
 * step calls them, so the screen always answers the address that names
 * it; the view's own pushState fires no popstate of its own.
 */
const followers = new Set<Follower>();

/** Whether a window is shut: its address can no longer be read or written. @param {Window} w */
function shut(w: Window): boolean {
  try {
    return w.closed === true || !w.document;
  } catch {
    return true;
  }
}

/**
 * Writes a route to the location, as history's step or its replacement:
 * under the page's base (baseOf(d), "" when it names none) the address
 * is the route's own path, query and hash, the form the built driver and
 * the shell open and read pages at; on a page with no base the frame's
 * own hash stays the route, as the prototype has it. A write of the
 * exact address already on screen adds no step, and a write settles an
 * uncanonical address to the canonical form. After a write that changed
 * the address it tells the followers, so what is drawn answers it; a
 * follower whose window is shut is stopped then, never called.
 * @param {History} history @param {Location} location @param {Route} r
 * @param {"push" | "replace"} mode @param {string} [base]
 */
export function writeRoute(history: History, location: Location, r: Route, mode: "push" | "replace", base = ""): void {
  const href = addressOf(base, r);
  // Only the canonical address already on screen is no write at all. An
  // uncanonical one (an unknown query, a trailing slash, a legacy hash
  // under the base) is settled to the canonical form, so the driver's
  // route and the view's own name one and the same view. Both sides are
  // the encoded form, as the location keeps it, and a page with no base
  // and no hash yet sits at "#/", the new chat, as the prototype reads it.
  const was = location.pathname + location.search + location.hash;
  if (base ? was === href : (location.hash || "#/") === href) return;
  try {
    history[mode === "push" ? "pushState" : "replaceState"](null, "", href);
  } catch {
    /* no history here */
  }
  if (location.pathname + location.search + location.hash === was) return;
  for (const follower of [...followers]) {
    if (shut(follower.w)) follower.stop();
    else if (follower.at === location && followers.has(follower)) follower.hear();
  }
}

/**
 * The reload's half of the address: the route the page opened at,
 * written back in place as it reads, with no step of its own. Keys and
 * values the route does not know drop out, and an address already in
 * canonical form is left as it is. Followers hear it as any write.
 * @param {Window} w
 */
export function settleRoute(w: Window): void {
  if (shut(w)) return;
  const base = baseOf(w.document);
  writeRoute(w.history, w.location, routeFromLocation(w.location, base), "replace", base);
}

/**
 * The one way to follow the address: calls `fn` with the location's
 * route on every back and forward step and on every write of the view's
 * own, read the way read does, under the page's base, so a step back to
 * the entry address names the chat it opened at and not an unknown one;
 * and returns the way to stop. Once stopped, or once its window is shut,
 * `fn` is never called again and the window keeps no listener of it.
 * @param {Window} w @param {(r: Route) => void} fn
 */
export function followRoute(w: Window, fn: (r: Route) => void): () => void {
  const base = w.document ? baseOf(w.document) : "";
  const stop = (): void => {
    followers.delete(follower);
    w.removeEventListener("popstate", hear);
  };
  const hear = (): void => {
    if (!followers.has(follower)) return;
    if (shut(w)) return stop();
    fn(routeFromLocation(w.location, base));
  };
  const follower: Follower = { at: w.location, w, hear, stop };
  followers.add(follower);
  w.addEventListener("popstate", hear);
  return stop;
}
