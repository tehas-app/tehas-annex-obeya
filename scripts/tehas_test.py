#!/usr/bin/env python3
"""Tests of scripts/tehas.py that need no network: the development pull and
the pull from tehas's v2 branch.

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


class BranchPull(DevPull):
    """The pull from tehas's refactor/coding-standard-v2, from a local repository."""

    def setUp(self):
        super().setUp()
        git = ["git", "-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"]
        run(*git, "branch", "refactor/coding-standard-v2", cwd=self.tehas)
        run(*git, "checkout", "-q", "-b", "elsewhere", cwd=self.tehas)
        with open(os.path.join(self.tehas, "host", "fun", "favicon.svg"), "w") as f:
            f.write("<svg>off the branch</svg>\n")
        run(*git, "commit", "-q", "-am", "off the branch", cwd=self.tehas)
        self.off = run("git", "rev-parse", "HEAD", cwd=self.tehas).stdout.strip()

    def tehas_py(self, *args):
        env = dict(os.environ, TEHAS_GIT_URL=self.tehas)
        return subprocess.run([sys.executable, "-I", os.path.join(self.obeya, "scripts", "tehas.py"), *args],
                              capture_output=True, text=True, env=env)

    # The development pull's own cases do not run again here.
    test_it_takes_only_a_full_commit_sha = None
    test_its_manifest_says_dev_and_the_commit = None
    test_it_reads_the_commit_not_the_working_tree = None
    test_the_gate_refuses_a_dev_manifest = None
    test_check_dev_finds_a_changed_or_extra_file = None
    test_a_kit_that_does_not_match_its_own_manifest_is_refused = None

    def test_it_takes_a_commit_the_branch_reaches(self):
        out = self.tehas_py("pull-branch", self.commit)
        self.assertEqual(out.returncode, 0, out.stderr)
        text = self.manifest()
        self.assertIn("NOT A RELEASE, and unsigned", text)
        self.assertIn(f"\nbranch refactor/coding-standard-v2\ncommit {self.commit}\nunsigned\n", text)
        self.assertNotIn("\ntag ", text)
        self.assertNotIn("\nrelease ", text)
        self.assertNotIn("dashboard.js", text)

    def test_it_refuses_a_commit_off_the_branch_or_not_a_sha(self):
        out = self.tehas_py("pull-branch", self.off)
        self.assertEqual(out.returncode, 1)
        self.assertIn("does not reach", out.stderr)
        for ref in ("refactor/coding-standard-v2", self.commit[:12]):
            out = self.tehas_py("pull-branch", ref)
            self.assertEqual(out.returncode, 1, ref)
            self.assertIn("not a full commit sha", out.stderr)
        self.assertFalse(os.path.exists(os.path.join(self.obeya, "vendor")))

    def test_it_refuses_a_commit_the_branch_no_longer_reaches(self):
        self.assertEqual(self.tehas_py("pull-branch", self.commit).returncode, 0)
        git = ["git", "-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"]
        run(*git, "checkout", "-q", "--orphan", "other", cwd=self.tehas)
        run(*git, "commit", "-q", "-m", "a new root", cwd=self.tehas)
        run(*git, "branch", "-f", "refactor/coding-standard-v2", "other", cwd=self.tehas)
        out = self.tehas_py("check", "--branch", "--again")
        self.assertEqual(out.returncode, 1)
        self.assertIn("does not reach", out.stderr)

    def test_only_check_branch_takes_it(self):
        self.assertEqual(self.tehas_py("pull-branch", self.commit).returncode, 0)
        for args in (["check"], ["check", "--again"], ["check", "--dev"]):
            out = self.tehas_py(*args)
            self.assertEqual(out.returncode, 1, args)
        self.assertIn("unsigned pull", self.tehas_py("check").stderr)
        for args in (["check", "--branch"], ["check", "--branch", "--again"]):
            out = self.tehas_py(*args)
            self.assertEqual(out.returncode, 0, (args, out.stderr))
            self.assertIn("NOT A RELEASE", out.stdout)

    def test_check_branch_finds_a_changed_file(self):
        self.assertEqual(self.tehas_py("pull-branch", self.commit).returncode, 0)
        with open(os.path.join(self.obeya, "vendor", "tehas", "host", "fun", "kit", "island.js"), "w") as f:
            f.write("edited\n")
        out = self.tehas_py("check", "--branch")
        self.assertEqual(out.returncode, 1)
        self.assertIn("island.js: differs", out.stderr)

    def test_check_branch_refuses_a_dev_pull(self):
        self.assertEqual(self.tehas_py("pull-dev", self.tehas, self.commit).returncode, 0)
        out = self.tehas_py("check", "--branch")
        self.assertEqual(out.returncode, 1)
        self.assertIn("development pull", out.stderr)


if __name__ == "__main__":
    unittest.main()
