// Markdown as Obeya shows it (A21): what people type and what the helper
// answers. Everything is escaped first, so no markup gets in; then the
// blocks, then inline code, strong, em and links, inline code and links set
// aside first, so nothing in them is formatted. A known ticket number and
// one's own chat id, in the address's form, link to their addresses. With
// `links: false` a link is shown as the text written, as a reply a plugin
// shaped is (D14). Pure: lookups are passed in.
import { CHAT_ID, chatAt } from "./obeya-route.js";

/**
 * @typedef {{
 *   base?: string,
 *   ticket?: (n: number) => string | null | undefined,
 *   chat?: (cid: string) => { helper: string, title: string } | null | undefined,
 *   cmd?: boolean,
 *   links?: boolean
 * }} Refs
 */

/** @param {string} t */
export const esc = (t) => t.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");

const SET = "\u0000";
const CHAT = new RegExp("(^|[^\\w#&])(?:([A-ZÄÖ][a-zäö]+))?#(" + CHAT_ID.source.slice(1, -1) + ")(?![\\w-])", "g");
const TICKET = /(^|[^\w#&])#([1-9]\d{0,8})(?![\w-])/g;

/** @param {string} t @param {Refs} o */
function inline(t, o) {
  /** @type {string[]} */
  const kept = [];
  /** @param {string} s */
  const keep = (s) => SET + (kept.push(s) - 1) + SET;
  const base = o.base || "";
  t = t
    .replace(/`([^`]+)`/g, (_, c) => keep("<code>" + c + "</code>"))
    .replace(/\[([^\]]+)\]\((https?:\/\/[^\s)]+)\)/g, (m, x, u) => o.links === false ? keep(m) : keep('<a href="' + u + '" target="_blank" rel="noopener noreferrer">' + x + "</a>"))
    .replace(CHAT, (m, pre, name, cid) => {
      const c = o.chat && o.chat(cid);
      if (!c) return m;
      return pre + keep('<a class="obeya-ref-chip obeya-joined" href="' + chatAt(base, { cid }) + '" title="' + esc(c.title) + '"><span class="obeya-rc-bot">' + esc(name || c.helper) + "</span>#" + cid + "</a>");
    })
    .replace(TICKET, (m, pre, n) => {
      const title = o.ticket && o.ticket(+n);
      if (title == null) return m;
      return pre + keep('<a class="obeya-ref-chip obeya-ticket" href="' + chatAt(base, { n: +n }) + '" title="' + esc(title) + '">#' + n + "</a>");
    })
    .replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>")
    .replace(/(^|[^*\w])\*([^*\n]+)\*(?!\w)/g, "$1<em>$2</em>")
    .replace(/(^|[^\w])_([^_\n]+)_(?!\w)/g, "$1<em>$2</em>");
  for (let i = kept.length - 1; i >= 0; i--) t = t.split(SET + i + SET).join(kept[i]);
  return t;
}

const BLOCK = /^(```|\s*[-*] |\s*\d+[.)] |&gt; ?|#{1,6} )/;

/** @param {string} text @param {Refs} [o] @returns {string} HTML, every run of text escaped */
export function render(text, o = {}) {
  /** @type {string[]} */
  const out = [];
  const lines = esc(String(text).replace(/\u0000/g, "")).split("\n");
  let first = true;
  /** @param {string} t */
  const lead = (t) => {
    if (!first) return inline(t, o);
    first = false;
    const m = o.cmd && t.match(/^\/([a-z][a-z0-9-]{0,31})(?=\s|$)/);
    return m ? '<span class="obeya-cmd-chip">' + m[0] + "</span>" + inline(t.slice(m[0].length), o) : inline(t, o);
  };
  for (let i = 0; i < lines.length;) {
    const l = lines[i];
    /** @param {RegExp} re @param {(s: string) => string} each */
    const run = (re, each) => { const it = []; while (i < lines.length && re.test(lines[i])) it.push(each(lines[i++].replace(re, ""))); return it; };
    if (/^```/.test(l)) {
      const code = [];
      i++;
      while (i < lines.length && !/^```/.test(lines[i])) code.push(lines[i++]);
      i++;
      out.push("<pre><code>" + code.join("\n") + "</code></pre>");
      first = false;
    } else if (/^\s*[-*] /.test(l)) out.push("<ul>" + run(/^\s*[-*] /, (s) => "<li>" + lead(s) + "</li>").join("") + "</ul>");
    else if (/^\s*\d+[.)] /.test(l)) out.push("<ol>" + run(/^\s*\d+[.)] /, (s) => "<li>" + lead(s) + "</li>").join("") + "</ol>");
    else if (/^&gt; ?/.test(l)) out.push("<blockquote>" + run(/^&gt; ?/, lead).join("<br>") + "</blockquote>");
    else if (/^#{1,6} /.test(l)) {
      const h = /** @type {RegExpMatchArray} */ (l.match(/^(#{1,6}) (.+)$/));
      const tag = h[1].length <= 2 ? "h3" : "h4";
      out.push("<" + tag + ">" + lead(h[2]) + "</" + tag + ">");
      i++;
    } else if (!l.trim()) i++;
    else {
      const para = [];
      while (i < lines.length && lines[i].trim() && !BLOCK.test(lines[i])) para.push(lead(lines[i++]));
      out.push("<p>" + para.join("<br>") + "</p>");
    }
  }
  return out.join("");
}
