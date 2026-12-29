#!/usr/bin/env python3
# Copyright 2026 Jani Tarvainen
# SPDX-License-Identifier: Apache-2.0
"""Tests of scripts/licences.py. Run: python3 -I scripts/licences_test.py"""

import os
import re
import subprocess
import sys
import tempfile
import tomllib
import unittest

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.realpath(__file__))
sys.path.insert(0, HERE)
import licences  # noqa: E402


def crate(folder, name, files):
    at = os.path.join(folder, name)
    os.mkdir(at)
    for file, words in files.items():
        with open(os.path.join(at, file), "w", encoding="utf-8") as f:
            f.write(words)
    return {"name": name, "version": "1.0.0", "license": "MIT", "repository": None, "manifest_path": os.path.join(at, "Cargo.toml")}


def zig(folder, musl):
    """A made-up folder of zig, whose musl says `musl`."""
    at = os.path.join(folder, "zig")
    os.makedirs(os.path.join(at, "lib/libc/musl"))
    for name, words in (("lib/libc/musl/COPYRIGHT", musl), ("LICENSE", "The words of zig")):
        with open(os.path.join(at, name), "w", encoding="utf-8") as f:
            f.write(words)
    return at


def written(out, from_zig):
    subprocess.run([sys.executable, "-I", os.path.join(HERE, "licences.py"), "--out", out, "--zig", from_zig], check=True, stdout=subprocess.DEVNULL)


class Licences(unittest.TestCase):
    def test_a_zig_without_musl_s_own_text_stops_the_release(self):
        with tempfile.TemporaryDirectory() as d:
            at = zig(d, "Includes portions of musl libc")
            with self.assertRaisesRegex(SystemExit, "does not begin as musl's own text does"):
                licences.linked(at)
            os.remove(os.path.join(at, "lib/libc/musl/COPYRIGHT"))
            with self.assertRaisesRegex(SystemExit, "is not there"):
                licences.linked(at)

    def test_a_release_writes_the_texts_between_the_room_and_the_packs(self):
        with open(os.path.join(HERE, "..", ".github/workflows/release.yml"), encoding="utf-8") as f:
            lines = [line.strip() for line in f if not line.strip().startswith("#")]
        places = [[i for i, line in enumerate(lines) if words in line] for words in ("npm run build", 'python3 -I scripts/licences.py --zig "$RUNNER_TEMP/zig-', "scripts/pack-release.sh ")]
        self.assertEqual([len(p) for p in places], [1, 1, 1])
        self.assertEqual(places, sorted(places))
        # The zig it names is the one that the step before unpacked.
        named = re.search(r"/(zig-[^\"]+)\"", lines[places[1][0]])[1]
        self.assertTrue(any(line.endswith(f"/{named}.tar.xz") for line in lines), named)

    def test_each_licence_file_is_taken_whole_and_nothing_else(self):
        with tempfile.TemporaryDirectory() as d:
            files = {"LICENSE-MIT": "Copyright A", "LICENCE": "Copyright B", "COPYING.md": "C", "NOTICE": "D", "UNLICENSE": "E", "license.rs": "F", "licensing_notes": "no", "README.md": "no"}
            text = licences.crates([crate(d, "one", files)])
        taken = re.findall(r"^--- (\S+) ---$", text, re.M)
        self.assertEqual(taken, ["COPYING.md", "LICENCE", "LICENSE-MIT", "NOTICE", "UNLICENSE", "license.rs"])
        self.assertIn("Copyright A\n", text)

    def test_a_crate_with_no_text_stops_the_release_by_name(self):
        with tempfile.TemporaryDirectory() as d:
            packages = [crate(d, "one", {"LICENSE": "A"}), crate(d, "bare", {"README.md": "MIT"})]
            with self.assertRaises(SystemExit) as stop:
                licences.crates(packages)
        self.assertEqual(stop.exception.code, "licences: no licence file in the source of bare 1.0.0")

    def test_the_program_s_crates_are_all_there(self):
        """By Cargo.lock's own words: what the program needs, and each of theirs that is built in, has a text."""
        with tempfile.TemporaryDirectory() as d:
            out = os.path.join(d, "licences")
            written(out, zig(d, licences.MUSL + "\nCopyright M"))
            with open(os.path.join(out, "LIBC.txt"), encoding="utf-8") as f:
                self.assertRegex(f.read(), r"(?s)Copyright M\n.*The words of zig")
            with open(os.path.join(out, "OBEYA.txt"), encoding="utf-8") as f:
                own = f.read()
            for name in ("LICENSE", "NOTICE"):
                self.assertIn(licences.read(os.path.join(HERE, "..", name)), own)
            with open(os.path.join(out, "CRATES.txt"), encoding="utf-8") as f:
                named = set(re.findall(r"^={72}\n(\S+) (\S+)$", f.read(), re.M))
            self.assertEqual(sorted(os.listdir(out)), ["CRATES.txt", "LIBC.txt", "OBEYA.txt", "RUST.html", "SOLID.txt"])
        with open(os.path.join(HERE, "..", "Cargo.lock"), "rb") as f:
            outside = {(p["name"], p["version"]) for p in tomllib.load(f)["package"] if "source" in p}
        self.assertTrue(named and named <= outside, named - outside)
        # What cargo builds into the program, on each target of a release, however deep.
        built = set()
        for target in ("x86_64-unknown-linux-musl", "aarch64-unknown-linux-musl"):
            tree = subprocess.run(["cargo", "tree", "--locked", "-p", "obeya", "-e", "normal", "--target", target, "--prefix", "none", "--format", "{p}"], cwd=os.path.join(HERE, ".."), check=True, capture_output=True, text=True).stdout
            built |= {(n, v[1:]) for n, v in (line.split()[:2] for line in tree.splitlines() if line.strip())}
        self.assertEqual(named, built & outside)
        # Each crate that a manifest of ours names for the program, not for its tests.
        root = os.path.join(HERE, "..", "crates")
        ours = set()
        for part in sorted(os.listdir(root)):
            with open(os.path.join(root, part, "Cargo.toml"), "rb") as f:
                ours |= set(tomllib.load(f).get("dependencies", {}))
        direct = {n for n in ours if n in {name for name, _ in outside}}
        self.assertGreater(len(direct), 5)
        self.assertEqual(direct - {name for name, _ in named}, set())


if __name__ == "__main__":
    unittest.main()
