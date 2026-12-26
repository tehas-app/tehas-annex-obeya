// The one way a form of the room is sent. In the frame that shows the room
// (sandbox="allow-scripts" alone) some browsers drop a form's submission
// before the page hears of it: no field is checked and no `submit` event
// comes. Others give the event out there, as every browser does outside the
// frame. So the room never asks which kind it is in. A press on a submit
// button and Enter in a field are always taken here, the browser's own
// submission is always held back, and the form hears one `submit` event with
// the button that was pressed, once its fields have passed the browser's own
// check. A `submit` that the browser makes by itself, by a way not taken here,
// reaches the same listener. Every form of the room is heard through
// onSubmit, and every send by script goes through sendForm; no other file
// listens for `submit` or asks for one (tests/forms.test.mjs).

/** What sends a form when it is pressed. */
type Sender = HTMLButtonElement | HTMLInputElement;

/** The inputs in which Enter sends nothing by itself: a press on one is a press, or opens its own chooser. */
const BUTTONS = ["button", "submit", "reset", "image", "file", "color"];
/** The fields of which a form with no submit button may hold one alone, or Enter sends nothing (HTML, "Implicit submission"). */
const LINES = ["text", "search", "tel", "url", "email", "password", "date", "month", "week", "time", "datetime-local", "number"];

/** Whether a press on `el` sends its form. */
const sends = (el: Element): el is Sender =>
  (el.localName === "button" && (el as HTMLButtonElement).type === "submit") || (el.localName === "input" && ["submit", "image"].includes((el as HTMLInputElement).type));

/** Hears `form` being sent, by whatever way: `fn` gets the event, whose `submitter` is the button pressed. The page never leaves for it. */
export function onSubmit(form: HTMLFormElement, fn: (e: SubmitEvent) => void): void {
  form.addEventListener("submit", (e) => {
    e.preventDefault();
    fn(e);
  });
}

/**
 * Sends `form` as a press on `by` would: the fields are checked, the browser
 * tells the person of one that does not pass, and the form's listener hears
 * it when all do. Nothing leaves the page by itself.
 */
export function sendForm(form: HTMLFormElement, by: Sender | null = null): void {
  const w = form.ownerDocument.defaultView as (Window & typeof globalThis) | null;
  if (!w || !form.isConnected) return;
  if (!form.noValidate && !by?.formNoValidate && !form.reportValidity()) return;
  const e = new w.SubmitEvent("submit", { bubbles: true, cancelable: true, submitter: by });
  if (!form.dispatchEvent(e)) return;
  // A dialog's own form, heard by nobody, closes its dialog.
  if ((by?.getAttribute("formmethod") ?? form.getAttribute("method"))?.toLowerCase() !== "dialog") return;
  const dlg = form.closest("dialog");
  if (dlg?.open) dlg.close(by?.getAttribute("value") ?? undefined);
}

/** Takes every press and every Enter of the page that sends a form. Once per page, before its parts are mounted. */
export function takeForms(d: Document): void {
  const w = d.defaultView;
  if (!w) return;
  // On the window and on the way up, so that a part that took the press for
  // itself is heard first.
  w.addEventListener("click", (e) => {
    const b = (e.target as Element | null)?.closest?.("button, input");
    if (e.defaultPrevented || !b || !sends(b) || !b.form || b.matches(":disabled")) return;
    e.preventDefault();
    sendForm(b.form, b);
  });
  // `keypress` and not `keydown`: it does not come for a key that a part took,
  // nor for the Enter that ends a word being composed.
  w.addEventListener("keypress", (e) => {
    const field = e.target as HTMLInputElement | null;
    if (e.defaultPrevented || e.isComposing || e.key !== "Enter" || field?.localName !== "input" || !field.form || BUTTONS.includes(field.type)) return;
    e.preventDefault();
    const form = field.form;
    // The form's first submit button is pressed, wherever it stands; one that is off sends nothing.
    const first = [...d.querySelectorAll("button, input")].filter(sends).find((b) => b.form === form);
    if (first) return first.click();
    if ([...form.elements].filter((x) => x.localName === "input" && LINES.includes((x as HTMLInputElement).type)).length < 2) sendForm(form);
  });
}
