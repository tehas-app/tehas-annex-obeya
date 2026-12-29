#!/usr/bin/env python3
# Copyright 2026 Jani Tarvainen
# SPDX-License-Identifier: Apache-2.0
"""The licence texts of what a release package holds, written into the room's
built dist/, which every industry takes in a package:

    licences.py --zig DIR [--out DIR]

DIR of --zig is the folder of the zig that links the program, as the release
unpacks it; that of --out is plugin/room/dist/licences.

  OBEYA.txt      this repository's LICENSE and NOTICE
  CRATES.txt     each crate from outside that the program is built from, by
                 Cargo.lock, with the licence files of its own source
  LIBC.txt       the texts of musl, which zig links into the program, and of
                 zig for its own compiler-rt. The musl is zig's and not
                 Rust's, so its text is the one that lies beside it
  RUST.html      what Rust's toolchain says of its own library
  SOLID.txt      the texts of the Solid that the view loads

All are made from the locked sources and none is kept by hand. A crate with no
licence file stops the build of the package, by name (tehas-app/tehas-annex-obeya#677).
Run it after the room is built. Exit: 0 written, 1 something is missing."""

import argparse
import json
import os
import re
import shutil
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.realpath(__file__)))
TARGETS = ("x86_64-unknown-linux-musl", "aarch64-unknown-linux-musl")
TEXT = re.compile(r"(?i)^(licen[cs]e|copying|copyright|notice|unlicense)([-_.].*)?$")
# What the first line of musl's own text says; the word alone stands in others' texts too.
MUSL = "musl as a whole is licensed under the following standard MIT license:"
SOLID = "plugin/room/vendor/tehas/host/fun/kit/vendor/LICENSES"


def run(*words):
    done = subprocess.run(words, cwd=ROOT, capture_output=True, text=True)
    if done.returncode:
        sys.exit(f"licences: {' '.join(words[:2])} failed: {done.stderr.strip()[-400:]}")
    return done.stdout


def read(path):
    with open(path, encoding="utf-8", errors="replace") as f:
        return f.read().rstrip() + "\n"


def built_in(metadata):
    """The packages from outside that the program is built from, on any target."""
    found = set()
    for target in TARGETS:
        tree = run("cargo", "tree", "--locked", "-p", "obeya", "-e", "normal", "--target", target,
                   "--prefix", "none", "--format", "{p}")
        found |= {tuple(line.split()[:2]) for line in tree.splitlines() if line.strip()}
    packages = [p for p in metadata["packages"] if (p["name"], "v" + p["version"]) in found and p["source"]]
    return sorted(packages, key=lambda p: (p["name"], p["version"]))


def texts(package):
    """The licence files at the top of `package`'s source, by name."""
    folder = os.path.dirname(package["manifest_path"])
    names = sorted(n for n in os.listdir(folder) if TEXT.match(n) and os.path.isfile(os.path.join(folder, n)))
    return [(n, read(os.path.join(folder, n))) for n in names]


def crates(packages):
    """CRATES.txt of `packages`. One with no text ends the run, by name."""
    out, missing = [], []
    for p in packages:
        name, its = f"{p['name']} {p['version']}", texts(p)
        if not its:
            missing.append(name)
        out.append(f"{'=' * 72}\n{name}\n{p.get('license') or 'see below'}\n{p.get('repository') or ''}\n")
        out += [f"--- {file} ---\n\n{text}" for file, text in its]
    if missing:
        sys.exit("licences: no licence file in the source of " + ", ".join(missing))
    return "\n".join(out)


def linked(zig):
    """LIBC.txt: what the zig in the folder `zig` links beside Rust's own."""
    musl, own = (os.path.join(zig, name) for name in ("lib/libc/musl/COPYRIGHT", "LICENSE"))
    for path in (musl, own):
        if not os.path.isfile(path):
            sys.exit(f"licences: {path} is not there: --zig names the folder of the zig that links the program.")
    if not read(musl).startswith(MUSL):
        sys.exit(f"licences: {musl} does not begin as musl's own text does.")
    line = "=" * 72
    return f"{line}\nmusl, the C library\n\n{read(musl)}\n{line}\ncompiler-rt, by zig\n\n{read(own)}"


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("--out", default=os.path.join(ROOT, "plugin/room/dist/licences"))
    ask.add_argument("--zig", required=True)
    given = ask.parse_args()
    out = given.out
    packages = built_in(json.loads(run("cargo", "metadata", "--locked", "--format-version", "1")))
    if not packages:
        sys.exit("licences: cargo names no crate that the program is built from.")
    text = crates(packages)
    rust = os.path.join(run("rustc", "--print", "sysroot").strip(), "share/doc/rust/COPYRIGHT-library.html")
    if not os.path.isfile(rust) or not read(rust).strip():
        sys.exit("licences: the toolchain has no COPYRIGHT-library.html.")
    libc = linked(given.zig)
    if not os.path.isdir(os.path.dirname(out)):
        sys.exit(f"licences: {os.path.dirname(out)} is not there: build the room first.")
    shutil.rmtree(out, ignore_errors=True)
    os.mkdir(out)
    own = read(os.path.join(ROOT, "LICENSE")) + "\n" + "=" * 72 + "\nNOTICE\n\n" + read(os.path.join(ROOT, "NOTICE"))
    for name, words in (("OBEYA.txt", own), ("CRATES.txt", text), ("LIBC.txt", libc), ("SOLID.txt", read(os.path.join(ROOT, SOLID)))):
        with open(os.path.join(out, name), "w", encoding="utf-8") as f:
            f.write(words)
    shutil.copyfile(rust, os.path.join(out, "RUST.html"))
    print(f"licences: {len(packages)} crates in {out}")


if __name__ == "__main__":
    main()
