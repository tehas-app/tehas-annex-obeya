#!/usr/bin/env python3
"""The tehas files Obeya wears, pulled from one tehas release.

    scripts/tehas.py pull <tag> [--key FILE]
    scripts/tehas.py check [--again]

`pull` downloads the release tarball of tehas-app/tehas at <tag>, checks its
SHA-256 and its minisign signature (trusted comment "tehas <tag> <file>"),
takes the files Obeya needs and writes them to vendor/tehas/ with a MANIFEST
in tehas-industry's format (`cargo xtask tehas pull`), so one parser reads
both. The key is vendor/tehas/host/release/minisign.pub, or --key on the
first pull or a change of key; the tarball's own key must equal it.

`check` compares vendor/tehas/ with its MANIFEST: nothing missing, nothing
changed, nothing extra. With --again it also pulls the tag again and
compares the files, the commit and the tarball's hash.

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

REPO = "tehas-app/tehas"
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
VENDOR = os.path.join(ROOT, "vendor", "tehas")
MANIFEST = "MANIFEST"
KEY = "host/release/minisign.pub"
RELEASE_FILES = [
    KEY,
    "host/fun/theme-beesknees26.css",
    "host/fun/business.css",
    "host/fun/favicon.svg",
    "host/fun/tehas-logotype.svg",
    "host/fun/IBMPlex-OFL.txt",
]
HEAD = (
    "# The tehas files Obeya wears, at one tehas release, written by\n"
    "# `scripts/tehas.py pull <tag>`. Never edit this folder by hand:\n"
    "# run the step with the new tag. `scripts/tehas.py check --again`\n"
    "# pulls the tag again and compares.\n"
)


def fail(why):
    print("tehas: " + why, file=sys.stderr)
    sys.exit(1)


def check_tag(tag):
    # A prerelease is signed and published as a release is, so it may be
    # pinned: the factories run tehas's betas before 1.0.
    if not re.fullmatch(r"v\d+\.\d+\.\d+(-(alpha|beta|rc)\.\d+)?", tag):
        fail(f"{tag!r} is not a release tag like v1.0.0 or v1.0.0-beta.7")


def tarball(tag):
    return f"tehas-{tag}-linux-x86_64.tar.gz"


def wanted(path):
    if path in RELEASE_FILES:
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
    m = {"tag": None, "commit": None, "release": None, "files": {}}
    for line in text.splitlines():
        if not line or line.startswith("#"):
            continue
        w = line.split(" ")
        if w[0] in ("tag", "commit") and len(w) == 2:
            m[w[0]] = w[1]
        elif w[0] == "release" and len(w) == 3:
            m["release"] = w[2]
        elif w[0] == "file" and len(w) == 3:
            m["files"][w[2]] = w[1]
        else:
            fail(f"{MANIFEST}: a line it cannot read: {line!r}")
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


def pull_files(tag, key_text):
    name = tarball(tag)
    base = f"https://github.com/{REPO}/releases/download/{tag}/"
    data = fetch(base + name)
    verify(key_text, data, fetch(base + name + ".minisig"), fetch(base + name + ".sha256").decode(), tag)
    files = untar(data)
    for path in RELEASE_FILES:
        if path not in files:
            fail(f"{name} has no {path}")
    if not any(p.endswith(".woff2") for p in files):
        fail(f"{name} has no fonts")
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
    if os.path.isdir(VENDOR):
        shutil.rmtree(VENDOR)
    for path, data in files.items():
        at = os.path.join(VENDOR, path)
        os.makedirs(os.path.dirname(at), exist_ok=True)
        with open(at, "wb") as f:
            f.write(data)
    with open(os.path.join(VENDOR, MANIFEST), "w") as f:
        f.write(render(tag, commit, release, files))
    print(f"vendor/tehas: {len(files)} files from {tag} ({commit[:12]})")


def differences(want, have, tag):
    out = []
    for path, h in sorted(want.items()):
        if path not in have:
            out.append(f"{path}: missing")
        elif sha256(have[path]) != h:
            out.append(f"{path}: differs from {tag}")
    out += [f"{path}: not from {tag}" for path in sorted(set(have) - set(want))]
    return out


def check(again):
    path = os.path.join(VENDOR, MANIFEST)
    if not os.path.isfile(path):
        fail("vendor/tehas has no MANIFEST: run scripts/tehas.py pull <tag>")
    with open(path) as f:
        m = parse(f.read())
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
    else:
        print(__doc__.split("\n\n")[1], file=sys.stderr)
        sys.exit(64)


if __name__ == "__main__":
    main(sys.argv[1:])
