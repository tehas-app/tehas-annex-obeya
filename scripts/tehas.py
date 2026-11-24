#!/usr/bin/env python3
"""The tehas files Obeya wears, pulled from one tehas release.

    scripts/tehas.py pull <tag> [--key FILE]
    scripts/tehas.py check [--again]
    scripts/tehas.py pull-dev <tehas checkout> <commit>
    scripts/tehas.py check --dev
    scripts/tehas.py pull-branch <commit>
    scripts/tehas.py check --branch [--again]

`pull` downloads the release tarball of tehas-app/tehas-factory at <tag>, checks its
SHA-256 and its minisign signature (trusted comment "tehas <tag> <file>"),
takes the files Obeya needs and writes them to vendor/tehas/ with a MANIFEST
in tehas-industry's format (`cargo xtask tehas pull`), so one parser reads
both. The key is vendor/tehas/host/release/minisign.pub, or --key on the
first pull or a change of key; the tarball's own key must equal it.

`check` compares vendor/tehas/ with its MANIFEST: nothing missing, nothing
changed, nothing extra. With --again it also pulls the tag again and
compares the files, the commit and the tarball's hash.

`pull-dev` is for development only, before a signed tag holds what Obeya
needs (the kit, `host/fun/kit/`). It takes the same files from one commit
of a local tehas checkout, named by its full 40-hex sha, never a branch,
and writes a MANIFEST whose first line is `dev <sha>`. `check` refuses such
a MANIFEST, so the gate fails until the folder is pulled again from a signed
tag; `check --dev` compares the folder with it.

`pull-branch` is for Obeya's refactor/coding-standard-v2 branch only, while
nothing is tagged from the v2 branches until tehas 2.0.0, tehas-industry
2.0.0 and Obeya 1.0.0 are tagged together. It takes the files of one commit
on tehas's refactor/coding-standard-v2, named by its full sha, fetched from
GitHub, and refuses a commit the branch does not reach. Its MANIFEST names
the branch, the commit and `unsigned`. `check` refuses it; `check --branch`
compares the folder with it, and with --again fetches the branch again and
checks that it still reaches the commit and that the files are the same.
The workflow passes --branch only on Obeya's v2 branch, so the branch cannot
reach main with this pin: at the trio it moves to tehas's signed v2.0.0 tag.

Needs python3, curl, git and openssl 3 (for Ed25519). Nothing here takes a
token; the release is public.
"""

import base64
import hashlib
import io
import os
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile

REPO = "tehas-app/tehas-factory"
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
VENDOR = os.path.join(ROOT, "vendor", "tehas")
MANIFEST = "MANIFEST"
KEY = "host/release/minisign.pub"
RELEASE_FILES = [
    KEY,
    "host/fun/theme-beesknees26.css",
    "host/fun/pages.css",
    "host/fun/favicon.svg",
    "host/fun/tehas-logotype.svg",
    "host/fun/IBMPlex-OFL.txt",
]
KIT = "host/fun/kit/"
BRANCH = "refactor/coding-standard-v2"
# Where `pull-branch` fetches from; the tests point it at a local repository.
GIT_URL = os.environ.get("TEHAS_GIT_URL") or f"https://github.com/{REPO}"
HEAD = (
    "# The tehas files Obeya wears, at one tehas release, written by\n"
    "# `scripts/tehas.py pull <tag>`. Never edit this folder by hand:\n"
    "# run the step with the new tag. `scripts/tehas.py check --again`\n"
    "# pulls the tag again and compares.\n"
)
DEV_HEAD = (
    "# NOT A RELEASE. The tehas files Obeya wears, from one commit of a\n"
    "# tehas checkout, written by `scripts/tehas.py pull-dev`. The gate\n"
    "# refuses this MANIFEST: pull a signed tag before this merges.\n"
)
BRANCH_HEAD = (
    "# NOT A RELEASE, and unsigned. The tehas files Obeya wears, from one\n"
    "# commit on tehas's refactor/coding-standard-v2, written by\n"
    "# `scripts/tehas.py pull-branch <commit>`, for Obeya's v2 branch only.\n"
    "# At the trio it moves to tehas's signed v2.0.0 tag.\n"
)


def fail(why):
    print("tehas: " + why, file=sys.stderr)
    sys.exit(1)


def check_tag(tag):
    # A prerelease is signed and published as a release is, so it may be
    # pinned: the factories run tehas's betas before 1.0.
    if not re.fullmatch(r"v\d+\.\d+\.\d+(-(alpha|beta|rc)\.\d+)?", tag):
        fail(f"{tag!r} is not a release tag like v1.0.0 or v1.0.0-beta.7")


def check_sha(commit):
    if not re.fullmatch(r"[0-9a-f]{40}", commit):
        fail(f"{commit!r} is not a full commit sha: name the 40-hex commit, never a branch or a tag")


def tarball(tag):
    return f"tehas-{tag}-linux-x86_64.tar.gz"


def wanted(path):
    if path in RELEASE_FILES:
        return True
    if path.startswith(KIT) and all(p not in ("", ".", "..") for p in path[len(KIT):].split("/")):
        return True
    name = path[len("host/fun/"):] if path.startswith("host/fun/") else ""
    return name.startswith("IBMPlex") and name.endswith(".woff2") and "/" not in name


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def fetch(url):
    out = subprocess.run(
        ["curl", "-fsSL", "--proto", "=https", "--retry", "2", url],
        capture_output=True,
    )
    if out.returncode != 0:
        fail(f"cannot download {url}")
    return out.stdout


def key_bytes(text):
    """The key id and the Ed25519 key of a minisign public key file."""
    lines = [l for l in text.splitlines() if l and not l.startswith("untrusted comment:")]
    raw = base64.b64decode(lines[0]) if lines else b""
    if len(raw) != 42 or raw[:2] != b"Ed":
        fail("the minisign key is not one")
    return raw[2:10], raw[10:]


def ed25519_ok(key, message, signature):
    der = bytes.fromhex("302a300506032b6570032100") + key
    with tempfile.TemporaryDirectory() as tmp:
        paths = {}
        for name, data in (("key.der", der), ("msg", message), ("sig", signature)):
            paths[name] = os.path.join(tmp, name)
            with open(paths[name], "wb") as f:
                f.write(data)
        out = subprocess.run(
            ["openssl", "pkeyutl", "-verify", "-pubin", "-keyform", "DER",
             "-inkey", paths["key.der"], "-rawin", "-in", paths["msg"], "-sigfile", paths["sig"]],
            capture_output=True,
        )
        return out.returncode == 0


def verify(key_text, data, minisig, sha_line, tag):
    name = tarball(tag)
    words = sha_line.split()
    if len(words) != 2 or words[1].lstrip("*") != name or words[0] != sha256(data):
        fail(f"{name}: the SHA-256 does not match the release's")
    lines = minisig.decode().splitlines()
    if len(lines) < 4 or not lines[2].startswith("trusted comment: "):
        fail(f"{name}.minisig is not a minisign signature")
    sig = base64.b64decode(lines[1])
    trusted = lines[2][len("trusted comment: "):]
    glob = base64.b64decode(lines[3])
    key_id, key = key_bytes(key_text)
    if len(sig) != 74 or sig[2:10] != key_id:
        fail(f"{name} is not signed by the trusted key")
    message = hashlib.blake2b(data, digest_size=64).digest() if sig[:2] == b"ED" else data
    if not ed25519_ok(key, message, sig[10:]):
        fail(f"{name}: the signature does not hold")
    if not ed25519_ok(key, sig[10:] + trusted.encode(), glob):
        fail(f"{name}: the trusted comment is not signed")
    if trusted != f"tehas {tag} {name}":
        fail(f"{name}: the trusted comment names {trusted!r}")


def untar(data):
    out = {}
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as tar:
        for m in tar.getmembers():
            if not m.isfile() or "/" not in m.name:
                continue
            rest = m.name.split("/", 1)[1]
            if any(p in ("", "..") for p in rest.split("/")) or not wanted(rest):
                continue
            out[rest] = tar.extractfile(m).read()
    return out


def tag_commit(tag):
    out = subprocess.run(
        ["git", "ls-remote", f"https://github.com/{REPO}", f"refs/tags/{tag}", f"refs/tags/{tag}^{{}}"],
        capture_output=True, text=True,
    )
    if out.returncode != 0:
        fail(f"cannot read the tags of {REPO}")
    plain = peeled = None
    for line in out.stdout.splitlines():
        sha, ref = line.split("\t")
        if ref.endswith("^{}"):
            peeled = sha
        else:
            plain = sha
    if not (peeled or plain):
        fail(f"{REPO} has no tag {tag}")
    return peeled or plain


def render(tag, commit, release, files):
    out = HEAD + f"tag {tag}\ncommit {commit}\nrelease {tarball(tag)} {release}\n"
    for path in sorted(files):
        out += f"file {sha256(files[path])} {path}\n"
    return out


def parse(text):
    m = {"dev": None, "branch": None, "unsigned": False, "tag": None, "commit": None, "release": None, "files": {}}
    for line in text.splitlines():
        if not line or line.startswith("#"):
            continue
        w = line.split(" ")
        if w[0] in ("dev", "branch", "tag", "commit") and len(w) == 2:
            m[w[0]] = w[1]
        elif w == ["unsigned"]:
            m["unsigned"] = True
        elif w[0] == "release" and len(w) == 3:
            m["release"] = w[2]
        elif w[0] == "file" and len(w) == 3:
            m["files"][w[2]] = w[1]
        else:
            fail(f"{MANIFEST}: a line it cannot read: {line!r}")
    if m["dev"]:
        check_sha(m["dev"])
        if m["tag"] or m["release"] or m["commit"] != m["dev"]:
            fail(f"{MANIFEST}: a dev MANIFEST names its commit twice and no tag or release")
        return m
    if m["branch"] or m["unsigned"]:
        if m["branch"] != BRANCH or not m["unsigned"] or m["tag"] or m["release"] or not m["commit"]:
            fail(f"{MANIFEST}: a branch MANIFEST names {BRANCH}, its commit and unsigned, and no tag or release")
        check_sha(m["commit"])
        return m
    for k in ("tag", "commit", "release"):
        if not m[k]:
            fail(f"{MANIFEST} names no {k}")
    check_tag(m["tag"])
    return m


def read_folder():
    out = {}
    for base, _, names in os.walk(VENDOR):
        for name in names:
            path = os.path.join(base, name)
            rel = os.path.relpath(path, VENDOR).replace(os.sep, "/")
            if rel != MANIFEST:
                with open(path, "rb") as f:
                    out[rel] = f.read()
    return out


def complete(name, files):
    for path in RELEASE_FILES:
        if path not in files:
            fail(f"{name} has no {path}")
    if not any(p.endswith(".woff2") for p in files):
        fail(f"{name} has no fonts")
    if KIT + "MANIFEST" not in files:
        fail(f"{name} has no {KIT}MANIFEST")
    kit_matches(name, files)


def kit_matches(name, files):
    """The kit's own MANIFEST names every other kit file, by sha256 and size."""
    lines = files[KIT + "MANIFEST"].decode().splitlines()
    if not lines or not re.fullmatch(r"kit \d+", lines[0]):
        fail(f"{name}: {KIT}MANIFEST does not start with its kit number")
    listed = set()
    for line in lines[1:]:
        w = line.split(" ")
        if len(w) != 4 or w[0] != "file":
            fail(f"{name}: {KIT}MANIFEST has a line it cannot read: {line!r}")
        data = files.get(KIT + w[3])
        if data is None or sha256(data) != w[1] or str(len(data)) != w[2]:
            fail(f"{name}: {KIT}{w[3]} does not match the kit's MANIFEST")
        listed.add(KIT + w[3])
    extra = sorted(p for p in files if p.startswith(KIT) and p != KIT + "MANIFEST" and p not in listed)
    if extra:
        fail(f"{name}: not in the kit's MANIFEST: {', '.join(extra)}")


def pull_files(tag, key_text):
    name = tarball(tag)
    base = f"https://github.com/{REPO}/releases/download/{tag}/"
    data = fetch(base + name)
    verify(key_text, data, fetch(base + name + ".minisig"), fetch(base + name + ".sha256").decode(), tag)
    files = untar(data)
    complete(name, files)
    return files, sha256(data)


def pull(tag, key_file):
    check_tag(tag)
    trusted = key_file or os.path.join(VENDOR, KEY)
    if not os.path.isfile(trusted):
        fail("no trusted key: give --key with tehas's host/release/minisign.pub")
    with open(trusted) as f:
        key_text = f.read()
    files, release = pull_files(tag, key_text)
    if key_bytes(files[KEY].decode()) != key_bytes(key_text):
        fail(f"{tag} carries another key than the trusted one; check it, then pull with --key")
    commit = tag_commit(tag)
    write(files, render(tag, commit, release, files))
    print(f"vendor/tehas: {len(files)} files from {tag} ({commit[:12]})")


def write(files, manifest):
    if os.path.isdir(VENDOR):
        shutil.rmtree(VENDOR)
    for path, data in files.items():
        at = os.path.join(VENDOR, path)
        os.makedirs(os.path.dirname(at), exist_ok=True)
        with open(at, "wb") as f:
            f.write(data)
    with open(os.path.join(VENDOR, MANIFEST), "w") as f:
        f.write(manifest)


def git(checkout, *args):
    out = subprocess.run(["git", "-C", checkout, *args], capture_output=True)
    if out.returncode != 0:
        fail(f"git {' '.join(args)} failed in {checkout}")
    return out.stdout


def pull_dev(checkout, commit):
    """The files of one commit of a local checkout, by its full sha."""
    check_sha(commit)
    found = subprocess.run(["git", "-C", checkout, "rev-parse", "--verify", "--quiet", commit + "^{commit}"],
                           capture_output=True, text=True)
    if found.returncode != 0 or found.stdout.strip() != commit:
        fail(f"{checkout} has no commit {commit}")
    files = commit_files(checkout, commit)
    out = f"dev {commit}\n" + DEV_HEAD + f"commit {commit}\n"
    for path in sorted(files):
        out += f"file {sha256(files[path])} {path}\n"
    write(files, out)
    print(f"vendor/tehas: {len(files)} files from commit {commit[:12]}, NOT A RELEASE: repin to a signed tag")


def commit_files(checkout, commit):
    files = {}
    for path in git(checkout, "ls-tree", "-r", "--name-only", "-z", commit, "--", "host/").decode().split("\0"):
        if path and wanted(path):
            files[path] = git(checkout, "cat-file", "blob", f"{commit}:{path}")
    complete(f"commit {commit}", files)
    return files


def branch_files(commit):
    """The files of one commit that tehas's v2 branch reaches, fetched now."""
    check_sha(commit)
    with tempfile.TemporaryDirectory() as tmp:
        git(tmp, "init", "-q", "--bare")
        # Blobs come only for the files read, so this stays small.
        git(tmp, "fetch", "-q", "--filter=blob:none", GIT_URL, f"refs/heads/{BRANCH}:refs/heads/tip")
        # A commit the branch does not reach is not fetched, so either test fails it.
        found = subprocess.run(["git", "-C", tmp, "cat-file", "-e", commit + "^{commit}"], capture_output=True)
        reach = subprocess.run(["git", "-C", tmp, "merge-base", "--is-ancestor", commit, "tip"], capture_output=True)
        if found.returncode != 0 or reach.returncode != 0:
            fail(f"tehas's {BRANCH} does not reach {commit}")
        return commit_files(tmp, commit)


def pull_branch(commit):
    files = branch_files(commit)
    out = BRANCH_HEAD + f"branch {BRANCH}\ncommit {commit}\nunsigned\n"
    for path in sorted(files):
        out += f"file {sha256(files[path])} {path}\n"
    write(files, out)
    print(f"vendor/tehas: {len(files)} files from tehas's {BRANCH} at {commit[:12]}, unsigned, NOT A RELEASE")


def differences(want, have, tag):
    out = []
    for path, h in sorted(want.items()):
        if path not in have:
            out.append(f"{path}: missing")
        elif sha256(have[path]) != h:
            out.append(f"{path}: differs from {tag}")
    out += [f"{path}: not from {tag}" for path in sorted(set(have) - set(want))]
    return out


def check(again, dev=False, branch=False):
    path = os.path.join(VENDOR, MANIFEST)
    if not os.path.isfile(path):
        fail("vendor/tehas has no MANIFEST: run scripts/tehas.py pull <tag>")
    with open(path) as f:
        m = parse(f.read())
    if m["dev"] and not dev:
        fail(f"vendor/tehas is a development pull of tehas commit {m['dev']}, not a signed release: "
             "run scripts/tehas.py pull <tag> with a signed tag that holds it")
    if dev and not m["dev"]:
        fail("vendor/tehas is a release pull: run scripts/tehas.py check")
    if m["branch"] and not branch:
        fail(f"vendor/tehas is an unsigned pull of tehas's {BRANCH} at {m['commit']}, not a signed release: "
             "run scripts/tehas.py pull <tag> with tehas's signed tag")
    if branch and not m["branch"]:
        fail("vendor/tehas is not a branch pull: run scripts/tehas.py check")
    if branch:
        where = f"tehas's {BRANCH} at {m['commit'][:12]}"
        problems = differences(m["files"], read_folder(), where)
        if again and not problems:
            problems = differences({p: sha256(d) for p, d in branch_files(m["commit"]).items()}, read_folder(), where)
        for p in problems:
            print("tehas: " + p, file=sys.stderr)
        if problems:
            sys.exit(1)
        print(f"vendor/tehas matches {where}, unsigned, NOT A RELEASE")
        return
    if dev:
        problems = differences(m["files"], read_folder(), "commit " + m["dev"][:12])
        for p in problems:
            print("tehas: " + p, file=sys.stderr)
        if problems:
            sys.exit(1)
        print(f"vendor/tehas matches commit {m['dev']}, a development pull, NOT A RELEASE")
        return
    problems = differences(m["files"], read_folder(), m["tag"])
    if again and not problems:
        with open(os.path.join(VENDOR, KEY)) as f:
            files, release = pull_files(m["tag"], f.read())
        problems = differences({p: sha256(d) for p, d in files.items()}, read_folder(), m["tag"])
        if release != m["release"]:
            problems.append(f"{tarball(m['tag'])}: the release's hash changed")
        if tag_commit(m["tag"]) != m["commit"]:
            problems.append(f"{m['tag']}: the tag names another commit")
    for p in problems:
        print("tehas: " + p, file=sys.stderr)
    if problems:
        sys.exit(1)
    print(f"vendor/tehas matches {m['tag']}")


def main(args):
    if args[:1] == ["pull"] and len(args) in (2, 4) and (len(args) == 2 or args[2] == "--key"):
        pull(args[1], args[3] if len(args) == 4 else None)
    elif args in (["check"], ["check", "--again"]):
        check(len(args) == 2)
    elif args[:1] == ["pull-dev"] and len(args) == 3:
        pull_dev(args[1], args[2])
    elif args == ["check", "--dev"]:
        check(False, dev=True)
    elif args[:1] == ["pull-branch"] and len(args) == 2:
        pull_branch(args[1])
    elif args in (["check", "--branch"], ["check", "--branch", "--again"]):
        check(len(args) == 3, branch=True)
    else:
        print(__doc__.split("\n\n")[1], file=sys.stderr)
        sys.exit(64)


if __name__ == "__main__":
    main(sys.argv[1:])
