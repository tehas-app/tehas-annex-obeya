// The live stream: JSON lines over fetch (the spec, section 5), as the
// wizard's page reads its drafts. It reconnects at once when the server
// ends it, then backs off from 1 s to 30 s after a failure. A 401 or another
// 4xx stops it, with the server's sentence.

/**
 * @param {{
 *   fetch: import("./obeya-api.js").Fetch, url: string, each: (event: any) => void,
 *   stop: (why: string, status: number) => void, alive: () => boolean,
 *   wait: (ms: number) => Promise<void>
 * }} o
 * @returns {() => void} ends the stream
 */
export function follow(o) {
  let ended = false, back = 1000;
  const ac = new AbortController();
  const on = () => !ended && o.alive();
  (async () => {
    while (on()) {
      let failed = true;
      try {
        const r = await o.fetch(o.url, { credentials: "same-origin", headers: { accept: "application/x-ndjson" }, signal: ac.signal });
        if (r.status >= 400 && r.status < 500) {
          let why = "";
          try { why = (await r.json()).error || ""; } catch (_) { why = ""; }
          return o.stop(why, r.status);
        }
        if (r.ok && r.body) {
          const reader = r.body.getReader(), dec = new TextDecoder();
          let buf = "";
          for (;;) {
            const { done, value } = await reader.read();
            if (done || !on()) break;
            failed = false;
            back = 1000;
            buf += dec.decode(value, { stream: true });
            let at;
            while ((at = buf.indexOf("\n")) >= 0) {
              const line = buf.slice(0, at).trim();
              buf = buf.slice(at + 1);
              if (!line) continue;
              let ev = null;
              try { ev = JSON.parse(line); } catch (_) { ev = null; }
              if (ev && on()) o.each(ev);
            }
          }
        }
      } catch (_) { /* reconnect below */ }
      if (!on()) return;
      if (failed) { await o.wait(back); back = Math.min(back * 2, 30000); }
    }
  })();
  return () => { ended = true; ac.abort(); };
}
