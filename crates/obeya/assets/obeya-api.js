// The calls to Obeya's own server (the spec, section 5). Every answer comes
// back as its status and its JSON, never thrown: a call that could not be
// made is status 0. A 401 means the session ended; the page asks for a
// sign-in and keeps its address.

/** @typedef {{ status: number, body: any }} Answer */
/** @typedef {(input: string, init?: RequestInit) => Promise<Response>} Fetch */

/** Words for a call that could not be made, or came back without its own. */
export const DOWN = "Obeya cannot reach the factory's records just now. Try again soon.";

/**
 * @param {Fetch} fetch
 * @param {() => void} signIn called on a 401
 */
export function client(fetch, signIn) {
  /** @param {string} method @param {string} path @param {any} [body] @returns {Promise<Answer>} */
  return async function call(method, path, body) {
    /** @type {RequestInit} */
    const init = { method, credentials: "same-origin", headers: { accept: "application/json" } };
    if (body !== undefined) {
      init.body = JSON.stringify(body);
      init.headers = { accept: "application/json", "content-type": "application/json" };
    }
    try {
      const r = await fetch(path, init);
      let json = {};
      try { json = await r.json(); } catch (_) { json = {}; }
      if (r.status === 401) signIn();
      return { status: r.status, body: json };
    } catch (_) {
      return { status: 0, body: { error: DOWN } };
    }
  };
}

/** The sentence an answer gives for itself. @param {Answer} a */
export const why = (a) => (a.body && typeof a.body.error === "string" ? a.body.error : DOWN);
