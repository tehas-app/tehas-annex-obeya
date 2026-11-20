#!/usr/bin/env python3
"""Tests of scripts/tehas.py that need no network: the development pull.

    python3 -I scripts/tehas_test.py

Each case copies tehas.py into a folder of its own, so the vendor/ it writes
is that folder's, and pulls from a small tehas checkout made here with git.
"""

import hashlib
import os
import shutil
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))


def run(*args, cwd=None):
    return subprocess.run(list(args), cwd=cwd, capture_output=True, text=True)


def sha(data):
    return hashlib.sha256(data).hexdigest()


class DevPull(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.obeya = os.path.join(self.tmp, "obeya")
        os.makedirs(os.path.join(self.obeya, "scripts"))
        shutil.copy(os.path.join(HERE, "tehas.py"), os.path.join(self.obeya, "scripts", "tehas.py"))
        self.tehas = os.path.join(self.tmp, "tehas")
        files = {
            "host/release/minisign.pub": b"untrusted comment: key\nRWQ=\n",
            "host/fun/theme-beesknees26.css": b":root{}\n",
            "host/fun/business.css": b".topbar{}\n",
            "host/fun/favicon.svg": b"<svg/>\n",
            "host/fun/tehas-logotype.svg": b"<svg/>\n",
            "host/fun/IBMPlex-OFL.txt": b"OFL\n",
            "host/fun/IBMPlexSans-400.woff2": b"font",
            "host/fun/dashboard.js": b"not wanted\n",
            "host/fun/kit/island.js": b"export const island = 1;\n",
            "host/fun/kit/vendor/solid.js": b"export const html = 1;\n",
        }
        kit = ["kit 1"] + [
            f"file {sha(files[p])} {len(files[p])} {p[len('host/fun/kit/'):]}"
            for p in sorted(files) if p.startswith("host/fun/kit/")
        ]
        files["host/fun/kit/MANIFEST"] = ("\n".join(kit) + "\n").encode()
        for path, data in files.items():
            at = os.path.join(self.tehas, path)
            os.makedirs(os.path.dirname(at), exist_ok=True)
            with open(at, "wb") as f:
                f.write(data)
        git = ["git", "-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"]
        for step in (["init", "-q", "-b", "main"], ["add", "-A"], ["commit", "-q", "-m", "kit"]):
            self.assertEqual(run(*git, *step, cwd=self.tehas).returncode, 0)
        self.commit = run("git", "rev-parse", "HEAD", cwd=self.tehas).stdout.strip()

    def tearDown(self):
        shutil.rmtree(self.tmp)

    def tehas_py(self, *args):
        return run(sys.executable, "-I", os.path.join(self.obeya, "scripts", "tehas.py"), *args)

    def manifest(self):
        with open(os.path.join(self.obeya, "vendor", "tehas", "MANIFEST")) as f:
            return f.read()

    def test_it_takes_only_a_full_commit_sha(self):
        for ref in ("main", self.commit[:12], "HEAD", "v1.1.0"):
            out = self.tehas_py("pull-dev", self.tehas, ref)
            self.assertEqual(out.returncode, 1, ref)
            self.assertIn("not a full commit sha", out.stderr)
        self.assertFalse(os.path.exists(os.path.join(self.obeya, "vendor")))
        out = self.tehas_py("pull-dev", self.tehas, "0" * 40)
        self.assertEqual(out.returncode, 1)
        self.assertIn("has no commit", out.stderr)

    def test_its_manifest_says_dev_and_the_commit(self):
        out = self.tehas_py("pull-dev", self.tehas, self.commit)
        self.assertEqual(out.returncode, 0, out.stderr)
        text = self.manifest()
        self.assertEqual(text.splitlines()[0], "dev " + self.commit)
        self.assertIn("NOT A RELEASE", text)
        self.assertNotIn("\ntag ", text)
        self.assertNotIn("\nrelease ", text)
        self.assertIn(f"\ncommit {self.commit}\n", text)
        self.assertIn(" host/fun/kit/vendor/solid.js\n", text)
        self.assertNotIn("dashboard.js", text)
        with open(os.path.join(self.obeya, "vendor", "tehas", "host", "fun", "kit", "island.js"), "rb") as f:
            self.assertEqual(f.read(), b"export const island = 1;\n")

    def test_it_reads_the_commit_not_the_working_tree(self):
        with open(os.path.join(self.tehas, "host", "fun", "kit", "island.js"), "w") as f:
            f.write("changed, not committed\n")
        self.assertEqual(self.tehas_py("pull-dev", self.tehas, self.commit).returncode, 0)
        with open(os.path.join(self.obeya, "vendor", "tehas", "host", "fun", "kit", "island.js"), "rb") as f:
            self.assertEqual(f.read(), b"export const island = 1;\n")

    def test_the_gate_refuses_a_dev_manifest(self):
        self.assertEqual(self.tehas_py("pull-dev", self.tehas, self.commit).returncode, 0)
        for args in (["check"], ["check", "--again"]):
            out = self.tehas_py(*args)
            self.assertEqual(out.returncode, 1, args)
            self.assertIn("development pull", out.stderr)
            self.assertIn(self.commit, out.stderr)
        self.assertEqual(self.tehas_py("check", "--dev").returncode, 0)

    def test_check_dev_finds_a_changed_or_extra_file(self):
        self.assertEqual(self.tehas_py("pull-dev", self.tehas, self.commit).returncode, 0)
        kit = os.path.join(self.obeya, "vendor", "tehas", "host", "fun", "kit")
        with open(os.path.join(kit, "extra.js"), "w") as f:
            f.write("x\n")
        out = self.tehas_py("check", "--dev")
        self.assertEqual(out.returncode, 1)
        self.assertIn("extra.js: not from", out.stderr)
        os.remove(os.path.join(kit, "extra.js"))
        with open(os.path.join(kit, "island.js"), "w") as f:
            f.write("edited\n")
        out = self.tehas_py("check", "--dev")
        self.assertEqual(out.returncode, 1)
        self.assertIn("island.js: differs", out.stderr)

    def test_a_kit_that_does_not_match_its_own_manifest_is_refused(self):
        with open(os.path.join(self.tehas, "host", "fun", "kit", "island.js"), "w") as f:
            f.write("edited after the kit's MANIFEST\n")
        git = ["git", "-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"]
        run(*git, "commit", "-q", "-am", "edit", cwd=self.tehas)
        commit = run("git", "rev-parse", "HEAD", cwd=self.tehas).stdout.strip()
        out = self.tehas_py("pull-dev", self.tehas, commit)
        self.assertEqual(out.returncode, 1)
        self.assertIn("does not match the kit's MANIFEST", out.stderr)


if __name__ == "__main__":
    unittest.main()
