// Obeya's short wording, the words every part of the room says: the
// page's own sentences, held equal to the prototype's, ages and sizes,
// the hour's greeting and the repository's name from a ticket's address.
// The words that stand in for what cannot be read name that, and nothing
// else (hard rule 4). Pure: no DOM, no clock read from the world, no
// network (std4 R13).
import type { Answer } from "./types.js";

/** What shows in place of what industry cannot give now. */
export const DOWN = "Cannot read the factory now.";
export const PLACES_UNREAD = "The releases cannot be read now.";
export const NOTHING_NEEDS = "Nothing needs you right now.";
export const NOT_HERE = "This chat is not here.";

/** The greeting's own hours, as the prototype says them. @param {number} h */
const word = (h: number): string => (h < 12 ? "Good morning" : h < 18 ? "Good afternoon" : "Good evening");

/** The greeting of the hour, without the person's name yet. @param {Date} at */
export function hour(at: Date): string {
  return word(at.getHours());
}

/** Milliseconds from a time in seconds or milliseconds. @param {number} at */
export const ms = (at: number): number => (at < 1e11 ? at * 1000 : at);

/** How long ago, in words. @param {number} at @param {number} now */
export function ago(at: number, now: number): string {
  const m = Math.round((now - ms(at)) / 60000);
  if (m < 1) return "just now";
  if (m < 60) return m + " min ago";
  if (m < 1440) return Math.round(m / 60) + " h ago";
  const d = Math.round(m / 1440);
  return d + (d === 1 ? " day ago" : " days ago");
}

/** An age for a narrow column: "now", "5m", "3 h", "2 d". @param {number} at @param {number} now */
export function short(at: number, now: number): string {
  const m = Math.round((now - ms(at)) / 60000);
  return m < 1 ? "now" : m < 60 ? m + "m" : m < 1440 ? Math.round(m / 60) + " h" : Math.round(m / 1440) + " d";
}

/** "0.9" of "0.9 Ripeä Ilves". @param {string | null | undefined} title */
export const minor = (title: string | null | undefined): string => String(title || "").split(" ")[0] ?? "";

/** A file's size in words. @param {number} b */
export const sizeOf = (b: number): string => (b < 1024 ? b + " B" : b < 1048576 ? Math.round(b / 1024) + " KB" : (b / 1048576).toFixed(1) + " MB");

/**
 * The repository a ticket's address names: the path's second part, as in
 * host/owner/repository/issues/n. Null when it names none.
 * @param {string | undefined} url
 */
export function repoName(url: string | undefined): string | null {
  try {
    const p = new URL(url || "").pathname.split("/").filter(Boolean);
    return p.length >= 2 ? (p[1] ?? null) : null;
  } catch {
    return null;
  }
}

/** What the server tells the person of what is done besides that it is, "" for nothing. */
function noticeOf(a: Answer): string {
  const b = a.body as { notice?: unknown } | null;
  return b && typeof b === "object" && typeof b.notice === "string" ? b.notice : "";
}

/** The server's notice of what is done, else `words`. @param {Answer} a @param {string} words */
export const doneOf = (a: Answer, words: string): string => noticeOf(a) || words;

/** How the note of `doneOf` is said: the server says its notice once, so it stays until it is closed. @param {Answer} a */
export const staysOf = (a: Answer): "stays" | undefined => (noticeOf(a) ? "stays" : undefined);
