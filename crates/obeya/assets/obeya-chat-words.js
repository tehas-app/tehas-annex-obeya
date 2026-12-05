// The chat kinds: what a chat is about, and how its row reads. Pure.
/** @import { ChatLike } from "./obeya-types" */

/** A chat that shapes a new ticket, not yet about one. @param {{ kind: string }} c */
export const isWizard = (c) => c.kind === "wizard";

/** A chat about an epic. @param {{ kind: string }} c */
export const isEpic = (c) => c.kind === "epic";

/** A chat about one ticket, not an epic. @param {{ kind: string }} c */
export const aboutTicket = (c) => c.kind === "ticket";

/** A chat no longer listed reads as a new one. @param {ChatLike | undefined} c */
export const chatTitle = (c) => (c && !isWizard(c) && c.ticket ? "#" + c.ticket + " " : "") + ((c && c.title) || "New chat");

/** @param {ChatLike} c @returns {[string, string]} */
export const chatKind = (c) => (isEpic(c) ? ["Epic", "obeya-k-epic"] : aboutTicket(c) ? ["Ticket", "obeya-k-ticket"] : ["New ticket", "obeya-k-wizard"]);

/** @param {ChatLike & { waiting?: boolean }} c */
export function chatState(c) {
  if (c.waiting) return "Waiting on your choice";
  if (!isWizard(c)) return isEpic(c) ? "About an epic" : "About a ticket";
  return c.filed ? (c.joined ? "Filed into #" : "Filed #") + c.filed : c.draft === "kept" ? "Draft kept" : c.title ? "In progress" : "New chat";
}
