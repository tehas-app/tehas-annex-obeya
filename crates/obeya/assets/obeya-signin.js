// Signing in (the spec, section 4): the landing site's sign-in opens in a
// pop-up with the challenge of a verifier only this page holds, and the
// one-use code it posts back, from that origin and that pop-up alone, is
// traded for a session with the verifier. SHA-256 is computed here, since
// crypto.subtle is missing on a page served over plain http, as industry's
// wizard page does. Loaded when the page is signed out.
import { button, el, face } from "./obeya-kit.js";

/** @type {number[]} */
const K = [];
for (let n = 2; K.length < 64; n++) {
  let p = true;
  for (let d = 2; d * d <= n; d++) if (n % d === 0) p = false;
  if (p) K.push((Math.cbrt(n) % 1) * 2 ** 32 >>> 0);
}
const H = [2, 3, 5, 7, 11, 13, 17, 19].map((n) => (Math.sqrt(n) % 1) * 2 ** 32 >>> 0);

/** @param {Uint8Array} data @returns {Uint8Array} */
export function sha256(data) {
  const len = data.length, blocks = Math.ceil((len + 9) / 64), m = new Uint8Array(blocks * 64);
  m.set(data);
  m[len] = 0x80;
  const dv = new DataView(m.buffer);
  dv.setUint32(m.length - 8, Math.floor(len / 0x20000000));
  dv.setUint32(m.length - 4, (len * 8) >>> 0);
  const h = Uint32Array.from(H), w = new Uint32Array(64);
  /** @param {number} x @param {number} n */
  const rot = (x, n) => (x >>> n) | (x << (32 - n));
  for (let i = 0; i < blocks; i++) {
    for (let t = 0; t < 64; t++) {
      w[t] = t < 16 ? dv.getUint32(i * 64 + t * 4)
        : w[t - 16] + (rot(w[t - 15], 7) ^ rot(w[t - 15], 18) ^ (w[t - 15] >>> 3)) + w[t - 7] + (rot(w[t - 2], 17) ^ rot(w[t - 2], 19) ^ (w[t - 2] >>> 10));
    }
    let [a, b, c, d, e, f, g, k] = h;
    for (let t = 0; t < 64; t++) {
      const t1 = (k + (rot(e, 6) ^ rot(e, 11) ^ rot(e, 25)) + ((e & f) ^ (~e & g)) + K[t] + w[t]) >>> 0;
      const t2 = ((rot(a, 2) ^ rot(a, 13) ^ rot(a, 22)) + ((a & b) ^ (a & c) ^ (b & c))) >>> 0;
      k = g; g = f; f = e; e = (d + t1) >>> 0; d = c; c = b; b = a; a = (t1 + t2) >>> 0;
    }
    h[0] += a; h[1] += b; h[2] += c; h[3] += d; h[4] += e; h[5] += f; h[6] += g; h[7] += k;
  }
  const out = new Uint8Array(32), ov = new DataView(out.buffer);
  for (let i = 0; i < 8; i++) ov.setUint32(i * 4, h[i]);
  return out;
}

/** @param {Uint8Array} bytes */
export function b64url(bytes) {
  let s = "";
  for (const b of bytes) s += String.fromCharCode(b);
  return btoa(s).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

/**
 * Opens the sign-in pop-up, in the press itself so it is not blocked, and
 * resolves with the session's answer once the code is traded.
 * @param {Window} w @param {string} landing @param {(code: string, verifier: string) => Promise<boolean>} trade
 * @returns {Promise<boolean>} false when the pop-up was blocked or closed
 */
export function signIn(w, landing, trade) {
  const bytes = new Uint8Array(32);
  w.crypto.getRandomValues(bytes);
  const verifier = b64url(bytes), challenge = b64url(sha256(new TextEncoder().encode(verifier)));
  const popup = w.open(landing + "/auth/frame?origin=" + encodeURIComponent(w.location.origin) + "&challenge=" + challenge, "obeya-sign-in", "popup,width=520,height=680");
  if (!popup) return Promise.resolve(false);
  const from = new URL(landing).origin;
  return new Promise((done) => {
    const watch = w.setInterval(() => { if (popup.closed) { stop(); done(false); } }, 500);
    /** @param {MessageEvent} e */
    const take = async (e) => {
      if (e.origin !== from || e.source !== popup) return;
      const code = e.data && typeof e.data === "object" ? e.data.code : null;
      if (typeof code !== "string" || !code) return;
      stop();
      done(await trade(code, verifier));
    };
    const stop = () => { w.clearInterval(watch); w.removeEventListener("message", take); };
    w.addEventListener("message", take);
  });
}

/**
 * The card that asks for a sign-in, over the page; it keeps the address, and
 * the page starts again behind it once the session is there.
 * @param {any} P the page's context @param {string} text the server's sentence
 */
export function card(P, text) {
  const box = el("div", "obeya-signed-out"), inner = el("div"), msg = el("p");
  msg.setAttribute("role", "status");
  const go = button("obeya-btn obeya-primary", "Sign in", async () => {
    go.disabled = true;
    go.setAttribute("aria-busy", "true");
    const ok = await signIn(P.w, P.landing, async (code, verifier) => (await P.call("POST", "/api/session", { code, verifier })).status === 200);
    go.disabled = false;
    go.removeAttribute("aria-busy");
    if (!ok) { msg.textContent = "The sign-in did not finish. Allow pop-ups for this page, then press Sign in again."; return; }
    box.remove();
    P.set({ phase: "loading" });
    P.boot();
  });
  // The server's sentence may already say the chats are kept.
  const head = (text || "Sign in to carry on.").replace(/\s*Your chats are kept\.\s*$/, "") || "Sign in to carry on.";
  // The tehas wordmark the page's head carries, above the card.
  const mark = P.d.querySelector(".obeya-wordmark"), brand = mark ? /** @type {Element} */ (mark.cloneNode(true)) : null;
  if (brand) brand.classList.add("obeya-signed-out-mark");
  inner.append(...(brand ? [brand] : []), face("obeya-hello-face"), el("h1", null, head), el("p", null, "Your chats are kept."), go, msg);
  box.append(inner);
  P.body.append(box);
  go.focus();
}
