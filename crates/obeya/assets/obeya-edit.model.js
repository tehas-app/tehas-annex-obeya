// A change to a ticket's text as the change card shows it: runs of lines
// kept, taken out and put in, by the longest run they share. Pure.

/** Past this many line pairs the text is shown as all out, then all in. */
const MOST = 250000;

/**
 * The runs of lines from `was` to `now`.
 * @param {string} was @param {string} now @returns {{ kind: "same" | "out" | "in", lines: string[] }[]}
 */
export function lines(was, now) {
  const a = was.split("\n"), b = now.split("\n"), n = a.length, m = b.length;
  /** @type {("same" | "out" | "in")[]} */
  const ops = [];
  /** @type {string[]} */
  const text = [];
  if (n * m > MOST) {
    for (const l of a) { ops.push("out"); text.push(l); }
    for (const l of b) { ops.push("in"); text.push(l); }
  } else {
    const t = Array.from({ length: n + 1 }, () => new Array(m + 1).fill(0));
    for (let i = n - 1; i >= 0; i--) for (let j = m - 1; j >= 0; j--) t[i][j] = a[i] === b[j] ? t[i + 1][j + 1] + 1 : Math.max(t[i + 1][j], t[i][j + 1]);
    let i = 0, j = 0;
    while (i < n || j < m) {
      if (i < n && j < m && a[i] === b[j]) { ops.push("same"); text.push(a[i]); i++; j++; }
      else if (j < m && (i >= n || t[i][j + 1] > t[i + 1][j])) { ops.push("in"); text.push(b[j]); j++; }
      else { ops.push("out"); text.push(a[i]); i++; }
    }
  }
  /** @type {{ kind: "same" | "out" | "in", lines: string[] }[]} */
  const runs = [];
  ops.forEach((k, i) => {
    const last = runs[runs.length - 1];
    if (last && last.kind === k) last.lines.push(text[i]);
    else runs.push({ kind: k, lines: [text[i]] });
  });
  return runs;
}

/** The card's head, by the state of the change. @param {number} n @param {string} state */
export function headOf(n, state) {
  return state === "made" ? "Changed" : state === "replaced" ? "Replaced by a later proposal"
    : state === "stale" ? "Not changed: #" + n + "'s text changed since this was proposed" : "Proposed change to #" + n + " · not changed yet";
}
