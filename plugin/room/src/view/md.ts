// The one markdown renderer (the prototype's, 5243 to 5302): text is
// escaped first and never taken raw, so no source text reaches the page as
// markup. The blocks it knows: fenced code, the two lists, quotes,
// headings of one to six, paragraphs; inline: code, strong, the two
// stresses, and http links. Pure: text in, HTML text out.

/** Text as it may sit in HTML. @param {string} t */
export function esc(t: string): string {
  return t.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
}

/** One line's inline marks, with the code spans kept out of their way. @param {string} t */
export function inline(t: string): string {
  const code: string[] = [];
  return t
    .replace(/`([^`]+)`/g, (_m, c: string) => "\u0000" + (code.push(c) - 1) + "\u0000")
    .replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>")
    .replace(/(^|[^*\w])\*([^*\n]+)\*(?!\w)/g, "$1<em>$2</em>")
    .replace(/(^|[^\w])_([^_\n]+)_(?!\w)/g, "$1<em>$2</em>")
    .replace(/\[([^\]]+)\]\((https?:\/\/[^\s)]+)\)/g, '<a href="$2" target="_blank" rel="noopener noreferrer">$1</a>')
    .replace(/\u0000(\d+)\u0000/g, (_m, i: string) => "<code>" + code[Number(i)] + "</code>");
}

/** Markdown as HTML text, safe because every source character was escaped. @param {string} text */
export function md(text: string): string {
  const out: string[] = [];
  const lines = esc(text.replace(/\u0000/g, "")).split("\n");
  for (let i = 0; i < lines.length; ) {
    const l = lines[i] as string;
    if (/^```/.test(l)) {
      const code: string[] = [];
      i++;
      while (i < lines.length && !/^```/.test(lines[i] as string)) code.push(lines[i++] as string);
      i++;
      out.push("<pre><code>" + code.join("\n") + "</code></pre>");
      continue;
    }
    if (/^\s*[-*] /.test(l)) {
      const it: string[] = [];
      while (i < lines.length && /^\s*[-*] /.test(lines[i] as string)) it.push("<li>" + inline((lines[i++] as string).replace(/^\s*[-*] /, "")) + "</li>");
      out.push("<ul>" + it.join("") + "</ul>");
      continue;
    }
    if (/^\s*\d+[.)] /.test(l)) {
      const it: string[] = [];
      while (i < lines.length && /^\s*\d+[.)] /.test(lines[i] as string)) it.push("<li>" + inline((lines[i++] as string).replace(/^\s*\d+[.)] /, "")) + "</li>");
      out.push("<ol>" + it.join("") + "</ol>");
      continue;
    }
    if (/^&gt; ?/.test(l)) {
      const q2: string[] = [];
      while (i < lines.length && /^&gt; ?/.test(lines[i] as string)) q2.push(inline((lines[i++] as string).replace(/^&gt; ?/, "")));
      out.push("<blockquote>" + q2.join("<br>") + "</blockquote>");
      continue;
    }
    const h = l.match(/^(#{1,6}) (.+)$/);
    if (h) {
      const tag = (h[1] as string).length <= 2 ? "h3" : "h4";
      out.push("<" + tag + ">" + inline(h[2] as string) + "</" + tag + ">");
      i++;
      continue;
    }
    if (!l.trim()) {
      i++;
      continue;
    }
    // What no branch above took is a paragraph's first line, whatever it
    // looks like, as a heading's mark with nothing after it: so each turn
    // takes a line, and the text comes to its end.
    const para: string[] = [];
    do para.push(inline(lines[i++] as string));
    while (i < lines.length && (lines[i] as string).trim() && !/^(```|\s*[-*] |\s*\d+[.)] |&gt; ?|#{1,6} )/.test(lines[i] as string));
    out.push("<p>" + para.join("<br>") + "</p>");
  }
  return out.join("");
}
