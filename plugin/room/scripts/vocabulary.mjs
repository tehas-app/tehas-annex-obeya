// The vocabulary comparison of the sync design (plan 4a.3 item f), kept
// beside the other dev tools so the tests can share it: the room's own
// vocabulary.test.mjs runs it as npm test's sync check, and the
// oracle-enforcement test runs it against a temporary prototype. The check
// itself is explained in tests/vocabulary.test.mjs; its mode comes from the
// oracle's enforcement setting (scripts/oracle-enforcement.mjs): enforced,
// and a drift fails the check; disabled, and every drift name is reported
// and the check passes. Dev only: nothing here is served or shipped.
import { readFileSync, readdirSync, appendFileSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { enforcement } from "./oracle-enforcement.mjs";

// Three kinds, matched whole and at the start of a name: a custom
// property, a data attribute, and a plain name. The data branch comes
// first so its prefix is not read as a plain name, and both the data and
// the plain branch refuse a name that runs on from a dash or a word: the
// custom property --data-obeya-x is not the data attribute data-obeya-x,
// just as --obeya-x is not the plain name obeya-x.
const NAME = /(--obeya-[a-z0-9-]+|(?<![-\w])data-obeya-[a-z0-9-]+|(?<![-\w])obeya-[a-z0-9-]+)/g;
const KINDS = ["property", "data", "plain"];
const kindOf = (name) =>
  name.startsWith("--") ? "property" : name.startsWith("data-") ? "data" : "plain";

/**
 * The obeya- names in a text, by kind.
 * @param {string} text
 * @returns {{ property: Set<string>, data: Set<string>, plain: Set<string> }}
 */
export function namesIn(text) {
  const byKind = { property: new Set(), data: new Set(), plain: new Set() };
  for (const m of text.matchAll(NAME)) byKind[kindOf(m[0])].add(m[0]);
  return byKind;
}

/**
 * The names the prototype lacks: every obeya- name the view's sources use,
 * by kind, that the prototype's index.html does not carry as the same kind.
 * Each is returned as "kind:name", in kind order then first-use order.
 * @param {string} prototypeDir the folder holding the prototype's index.html
 * @param {string} viewDir the folder holding the view's sources, recursively
 * @returns {string[]}
 */
export function drift(prototypeDir, viewDir) {
  const prototype = namesIn(readFileSync(join(prototypeDir, "index.html"), "utf8"));
  const view = { property: new Set(), data: new Set(), plain: new Set() };
  for (const entry of readdirSync(viewDir, { recursive: true, withFileTypes: true })) {
    if (!entry.isFile()) continue;
    const text = readFileSync(join(entry.parentPath ?? entry.path, entry.name), "utf8");
    const found = namesIn(text);
    for (const kind of KINDS) {
      for (const name of found[kind]) view[kind].add(name);
    }
  }
  const missing = [];
  for (const kind of KINDS) {
    for (const name of view[kind]) {
      if (!prototype[kind].has(name)) missing.push(kind + ":" + name);
    }
  }
  return missing;
}

/**
 * The sync check as npm test's vocabulary test runs it. While the oracle is
 * enforced, a drift fails the check as a plain assertion. While it is
 * disabled, every drift name is reported through t.diagnostic, a section
 * naming the count and every name is appended to the step summary when one
 * is set, and the check passes. Returns the drift names either way.
 * @param {{ diagnostic: (message: string) => void }} t the running test
 * @param {{ prototypeDir: string, oracleDir: string, viewDir: string, summaryPath?: string | undefined }} dirs
 *   the prototype's folder, the oracle's folder that holds the enforcement
 *   setting, the view's sources, and the step summary to write; when given,
 *   it wins over GITHUB_STEP_SUMMARY, which is used when it is not
 * @returns {string[]} the drift names, "kind:name"
 */
export function syncCheck(t, { prototypeDir, oracleDir, viewDir, summaryPath }) {
  const missing = drift(prototypeDir, viewDir);
  if (enforcement(oracleDir) === "enforced") {
    assert.deepEqual(missing, [], "built-only names: " + missing.join(", "));
    return missing;
  }
  for (const name of missing) t.diagnostic("prototype sync drift: " + name);
  const summary = summaryPath ?? process.env.GITHUB_STEP_SUMMARY;
  if (summary) {
    // Done-when 3 of the enforcement setting: under CI the summary carries
    // every drift name, not only the count, one name to a line.
    const names = missing.map((name) => "- " + name).join("\n");
    appendFileSync(summary, "\nPrototype sync: " + missing.length + " drift names (oracle disabled)\n" + names + (missing.length ? "\n" : ""));
  }
  return missing;
}
