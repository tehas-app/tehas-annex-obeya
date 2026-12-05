// The page's addresses (the spec, section 3): every view on screen has one.
// The path names the chat, the query what is open over it. The served page
// has its routes under /f/<factory>; the prototype, a static file, carries
// the same route after "#". Pure: no window, no clock.
import { STAGES } from "./obeya-stage-words.js";

/** @typedef {{ cid?: string, n?: number }} ChatRef */
/** @typedef {{ kind: string, stage?: string, release?: string, in?: string, sort?: string, dir?: string, filter?: string }} ListRoute */
/** @typedef {{ chat: ChatRef | null, view: string | null, plan: boolean, list: ListRoute | null, q: string, m: number | null }} Route */

const VIEWS = ["ticket", "milestones", "commands"];
const KINDS = ["chats", "recent", "needs", "tasks", "stage", "release", "search"];
export const STAGE_IDS = STAGES.map(([k]) => k).concat("other");
const RELEASES = ["current", "next", "backlog", "all"];
/** Nine of these, at least one a letter, so an id never reads as a number. */
export const CHAT_ID = /^(?=[0-9]*[a-z])[abcdefghjkmnpqrstuvwxyz23456789]{9}$/;

/** @param {string} text a route: "/c/k7m2q9x4a?view=ticket#m-3" @returns {Route} */
export function parse(text) {
  /** @type {Route} */
  const r = { chat: null, view: null, plan: false, list: null, q: "", m: null };
  let rest = String(text || "");
  const hash = rest.indexOf("#");
  if (hash >= 0) {
    const m = rest.slice(hash + 1).match(/^m-([1-9]\d{0,8})$/);
    if (m) r.m = +m[1];
    rest = rest.slice(0, hash);
  }
  const ask = rest.indexOf("?");
  const path = ask >= 0 ? rest.slice(0, ask) : rest;
  let pm;
  if ((pm = path.match(/^\/c\/([^/]+)\/?$/))) r.chat = { cid: pm[1] };
  else if ((pm = path.match(/^\/t\/([1-9]\d{0,8})\/?$/))) r.chat = { n: +pm[1] };
  else if (path !== "" && path !== "/") r.chat = { cid: "" };
  /** @type {Record<string, string>} */
  const p = {};
  for (const part of (ask >= 0 ? rest.slice(ask + 1) : "").split("&")) {
    if (!part) continue;
    const eq = part.indexOf("="), k = eq < 0 ? part : part.slice(0, eq);
    let v = eq < 0 ? "" : part.slice(eq + 1);
    try { v = decodeURIComponent(v.replace(/\+/g, " ")); } catch (_) { v = ""; }
    if (!(k in p)) p[k] = v;
  }
  if (VIEWS.includes(p.view)) r.view = p.view;
  r.plan = r.view === "milestones" && p.plan === "auto";
  r.q = (p.q || "").trim().slice(0, 200);
  if (KINDS.includes(p.list)) {
    /** @type {ListRoute} */
    const l = { kind: p.list };
    if (l.kind === "stage") l.stage = STAGE_IDS.includes(p.stage) ? p.stage : "";
    if (l.kind === "release") l.release = RELEASES.includes(p.release) ? p.release : "all";
    if (l.kind === "search") l.in = p.in === "tickets" ? "tickets" : "chats";
    if (/^[a-z]{1,20}$/.test(p.sort || "")) l.sort = p.sort;
    if (p.dir === "asc" || p.dir === "desc") l.dir = p.dir;
    if (p.filter) l.filter = p.filter.slice(0, 200);
    if (l.stage !== "" && !(l.kind === "search" && !r.q)) r.list = l;
  }
  return r;
}

/**
 * The route of a location: the path under `base`, or after "#/" for the
 * prototype's form.
 * @param {{ pathname: string, search: string, hash: string }} loc
 * @param {string} base "/f/acme-web"
 */
export function at(loc, base) {
  if (loc.hash.startsWith("#/")) return parse(loc.hash.slice(1));
  const path = loc.pathname.startsWith(base) ? loc.pathname.slice(base.length) : "/";
  return parse((path || "/") + loc.search + loc.hash);
}

/**
 * A list's order when its address names none: its column and direction.
 * @param {ListRoute} l @returns {[string, string]}
 */
export function order(l) {
  const k = l.kind;
  return k === "chats" ? ["at", "asc"] : k === "recent" ? ["t", "desc"] : k === "needs" ? ["at", "desc"]
    : k === "search" ? (l.in === "chats" ? ["at", "asc"] : ["n", "asc"])
    : k === "release" ? [l.release !== "all" ? "stage" : "rel", "asc"] : [k === "stage" ? "n" : "stage", "asc"];
}

/** The served page's base: "/f/acme-web". @param {string} f */
export const baseOf = (f) => "/f/" + f;

/** A chat's or a ticket's own address under `base`. @param {string} base @param {ChatRef} c */
export const chatAt = (base, c) => base + (c.n ? "/t/" + c.n : "/c/" + c.cid);

/** @param {Route} r @returns {string} */
export function href(r) {
  const c = r.chat;
  const path = !c ? "/" : chatAt("", c);
  /** @type {string[]} */
  const qs = [];
  /** @param {string} k @param {string | null | undefined} v */
  const put = (k, v) => { if (v) qs.push(k + "=" + encodeURIComponent(v)); };
  put("view", r.view);
  if (r.view === "milestones" && r.plan) put("plan", "auto");
  const l = r.list;
  if (l) {
    put("list", l.kind); put("stage", l.stage); put("release", l.release); put("in", l.in);
    put("sort", l.sort); put("dir", l.dir); put("filter", l.filter);
  }
  put("q", r.q);
  return path + (qs.length ? "?" + qs.join("&") : "") + (r.m ? "#m-" + r.m : "");
}
