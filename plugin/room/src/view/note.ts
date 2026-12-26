// Where the page's note stands (app.ts makes it and says what it says).
// What is outside of an open modal dialog can be neither pressed nor
// reached by the keyboard, nor is it read out, so the note stands in the
// dialog that is on top, goes back to the page when that closes, and comes
// back when the dialog draws itself anew. The keyboard follows: one that
// was on the note's button stays on it as the note moves, and goes back to
// where it was before once the button is gone.

/** The note's element, by its name in the entry page. */
export const NOTE = "obeya-toast";

/** What is drawn in a sheet: all that is in it but the note, which only stands there. @param {Element} sheet */
export const drawnIn = (sheet: Element): Element[] => [...sheet.children].filter((c) => c.id !== NOTE);

/**
 * Puts `t` over everything open now. An open board or sheet is a modal
 * dialog, which the browser draws over any z-index; only what is shown after
 * it, as a popover is, lies over it.
 */
export function raise(t: HTMLElement | null): void {
  if (!t || typeof t.showPopover !== "function") return;
  t.popover = "manual";
  if (t.matches(":popover-open")) t.hidePopover();
  t.showPopover();
}

/** How app.ts moves the note: `show` for one that is said, or for none; `leave` before its button goes. */
export interface Stand {
  show(on: boolean): void;
  leave(): void;
}

/** Keeps the note `t` where it can be pressed, for as long as the page is open. @param {HTMLElement} t */
export function standNote(t: HTMLElement): Stand {
  const d = t.ownerDocument;
  const w = d.defaultView as Window & typeof globalThis;
  /** The dialogs open now, the last on top: the page does not say which is. */
  let open: HTMLDialogElement[] = [];
  let shown = false;
  /** Where the keyboard was before it came to the note. */
  let from: HTMLElement | null = null;
  /** What the keyboard was on last, also when that has left the page since. */
  let last: EventTarget | null = null;

  const top = (): HTMLElement => open.at(-1) ?? d.body;
  const nowhere = (): boolean => !d.activeElement || d.activeElement === d.body;

  /** Follows the dialogs that opened and closed; says whether any did. */
  const follow = (seen: MutationRecord[]): boolean => {
    let moved = false;
    for (const r of seen) {
      const x = r.target as Element;
      if (r.type !== "attributes" || x.tagName !== "DIALOG") continue;
      moved = true;
      open = open.filter((o) => o !== x);
      if (x.hasAttribute("open")) open.push(x as HTMLDialogElement);
    }
    open = open.filter((o) => o.isConnected);
    return moved;
  };
  const place = (again: boolean): void => {
    const at = shown ? top() : d.body;
    const away = t.parentElement !== at || !t.isConnected;
    if (away) at.append(t);
    if (shown && (away || again)) raise(t);
    if (shown && away && nowhere() && last instanceof w.HTMLElement && t.contains(last)) last.focus({ preventScroll: true });
  };
  const watch = new w.MutationObserver((seen) => place(follow(seen)));
  watch.observe(d.body, { subtree: true, childList: true, attributes: true, attributeFilter: ["open"] });

  d.addEventListener("focusin", (e) => {
    const was = e.relatedTarget;
    if (t.contains(e.target as Node) && was instanceof w.HTMLElement && !t.contains(was)) from = was;
    last = e.target;
  });

  return {
    show(on: boolean): void {
      follow(watch.takeRecords());
      shown = on;
      place(true);
    },
    leave(): void {
      if (!t.contains(d.activeElement)) return;
      const at = top();
      const near = open.length ? at.querySelectorAll<HTMLElement>(".obeya-close") : d.querySelectorAll<HTMLElement>("#obeya-newchat, #obeya-side-toggle");
      // What is hidden or shut off takes no keyboard: the next one is asked.
      for (const to of [from, ...near, ...at.querySelectorAll<HTMLElement>("button")]) {
        if (!to || !at.contains(to) || t.contains(to)) continue;
        to.focus({ preventScroll: true });
        if (d.activeElement === to) break;
      }
      from = null;
    },
  };
}
