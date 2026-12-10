// The reader of the oracle's enforcement setting: one word, enforced or
// disabled, in the file `enforcement` beside the scenarios. The setting is
// dev only: the release pack is made from plugin/room/dist/ alone and
// leaves out prototype/, so the file can never reach a person. A missing
// file means disabled because disabled is the setting's declared default
// for a UI plugin (owner ruling: the oracle is optional, enforced or
// disabled, default disabled). The reader ignores surrounding whitespace
// (spaces, tabs, CRLF, a trailing newline); any other content is an error
// that names the file, so a guess is never read as a setting (hard rule 4,
// fail closed). The vocabulary sync check, CI's pages step and
// scripts/gate.sh all read the setting here. As a CLI the script prints the
// word alone, so CI reads it with one call.
import { existsSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const VALUES = ["enforced", "disabled"];

/** The room's own oracle folder, so the CLI needs no argument. */
const ORACLE = join(dirname(dirname(fileURLToPath(import.meta.url))), "prototype", "oracle");

/**
 * The setting's word for the folder that holds the file `enforcement`.
 * @param {string} dir the folder to read the setting from
 * @returns {"enforced" | "disabled"}
 */
export function enforcement(dir) {
  const file = join(dir, "enforcement");
  if (!existsSync(file)) return "disabled";
  const word = readFileSync(file, "utf8").trim();
  if (!VALUES.includes(word)) {
    throw new Error(`the oracle's enforcement setting must say enforced or disabled, and ${file} says ${JSON.stringify(word)}`);
  }
  return /** @type {"enforced" | "disabled"} */ (word);
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  console.log(enforcement(process.argv[2] ?? ORACLE));
}
