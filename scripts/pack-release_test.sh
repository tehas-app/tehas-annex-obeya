#!/usr/bin/env bash
# The release's own checks, run by the gate and by the release workflow
# before it builds: the version and tag forms, which tehas check a version's
# kit gets, which stages may be released without the Kani proofs, that
# every crate holding cfg(kani) code is named on release.yml's KANI_CRATES
# line, that release.yml's tag filter lists the stages that
# release-version.sh does (within the limits written at same_stages), and
# that a pack of a tree without plugin/room holds the program alone, at the
# top, executable and owned by root, with a hash that holds, that the
# x86_64 pack writes the program's own requires --json and the aarch64
# pack none, and bad arguments are refused; that each pack of a tree with
# a fake room plugin holds it under plugin/room/ beside the program, the
# built plugin alone, as industry's vouch reads an annex package: its
# index complete and holding, and its manifest carrying requires.annex
# {"obeya": the tag's <major>.<minor>}, repo_id and commit from the
# environment; that a source naming any of the three, another
# requires.obeya, or a missing or malformed repo_id or commit is refused;
# and that a tree without plugin/room packs as before and says so. With
# minisign on PATH it also signs the packs and the requires file with a
# throwaway key made in a temporary directory, removed after, and checks
# each trusted comment. It ends with release-jobs_test.sh, the checks of the
# workflow's two jobs.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)

fail() {
  echo "pack-release: $1" >&2
  exit 1
}

# The version forms, as every release script and workflow reads them.
# shellcheck source=scripts/release-version.sh
. "$root/scripts/release-version.sh"
for t in v1.0.0 v1.0.0-alpha.1 v1.0.0-alpha.12 v1.0.0-beta.12 v1.0.0-rc.1 v1.0.0-rc.12; do release_tag "$t" || fail "$t is not taken as a release tag"; done
for t in 1.0.0 v1.0.0-dev.1 v1.0.0-alpha v1.0.0-alphax.1 v1.0.0-alpha.1x v1.0.0-beta v1.0.0-betax.1 v1.0.0-beta.1x v1.0; do
  if release_tag "$t"; then fail "$t is taken as a release tag"; fi
done
release_version 1.0.0-beta.1 || fail "1.0.0-beta.1 is not taken as a version"
release_version 1.0.0-rc.1 || fail "1.0.0-rc.1 is not taken as a version"
for v in 1.0.0-rc 1.0.0-rc1 1.0.0-rc. 1.0.0-rc.1x 1.0.0-rcx.1 1.0.0-rc.1.2 1.0.0-RC.1 1.0.0-dev.1; do
  if release_version "$v"; then fail "$v is taken as a version"; fi
  if release_tag "v$v"; then fail "v$v is taken as a release tag"; fi
done
if release_version v1.0.0; then fail "a version is taken with its v"; fi
{ prerelease v1.0.0-beta.1 && prerelease 1.0.0-alpha.2; } || fail "an alpha or a beta is not a pre-release"
{ prerelease v1.0.0-rc.1 && prerelease 1.0.0-rc.12; } || fail "a release candidate is not a pre-release"
if prerelease v1.0.0; then fail "a final is taken as a pre-release"; fi
{ proofs_optional v1.0.0-alpha.1 && proofs_optional v1.0.0-beta.12; } ||
  fail "an alpha or a beta is let through as needing the proofs"
for t in v1.0.0 v1.0.0-rc.1 v1.0.0-rc.12 v1.0.0-beta.1x; do
  if proofs_optional "$t"; then fail "$t is let through without the proofs"; fi
done
[ "$(cd "$root" && crate_version)" = "$(sed -n 's/^version = "\(.*\)"$/\1/p' "$root/crates/obeya/Cargo.toml" | head -1)" ] ||
  fail "crate_version does not read crates/obeya's version"
# Which tehas check runs: an alpha's kit, or one on the v2 branch, may be
# unsigned; a beta's, a release candidate's or a final's never.
vendored() (
  python3() { echo "$*"; }
  cd "$(mktemp -d)" && mkdir -p vendor/tehas && echo "$1" >vendor/tehas/MANIFEST && shift
  check_vendored "$@"
)
[ "$(vendored unsigned 1.0.0-alpha.1 "" --again)" = "scripts/tehas.py check --branch --again" ] || fail "an alpha's unsigned kit is not checked by its commit"
[ "$(vendored unsigned 1.0.0-beta.1 "")" = "scripts/tehas.py check" ] || fail "a beta's unsigned kit is let through"
[ "$(vendored unsigned 1.0.0-rc.1 main)" = "scripts/tehas.py check" ] || fail "a release candidate's unsigned kit is let through"
[ "$(vendored unsigned 1.0.0-rc.1 "" --again)" = "scripts/tehas.py check --again" ] || fail "a release candidate tag's unsigned kit is let through"
[ "$(vendored unsigned 1.0.0 main)" = "scripts/tehas.py check" ] || fail "a final's unsigned kit is let through"
[ "$(vendored unsigned 1.0.0 refactor/coding-standard-v2)" = "scripts/tehas.py check --branch" ] || fail "the v2 branch's kit is not checked by its commit"
[ "$(vendored "release v2.0.0" 1.0.0-alpha.1 "")" = "scripts/tehas.py check" ] || fail "an alpha's signed kit is not checked as signed"

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
# A tree with the release scripts and no plugin/room: the packs below
# never read the real plugin, built or not.
bare=$tmp/bare
mkdir -p "$bare/scripts"
cp "$root/scripts/pack-release.sh" "$root/scripts/release-version.sh" "$bare/scripts/"
pack=$bare/scripts/pack-release.sh

# same_stages WORKFLOW SCRIPT: "same" when WORKFLOW's tag filter is a final
# and each stage of SCRIPT, and nothing else; if not, what differs: "<" is
# only in the filter, ">" only in SCRIPT. With no `    tags: [...]` line,
# or no release_stage of the shape below, it says which and never "same".
# It reads every line of that form in WORKFLOW, wherever it sits, not only
# on.push.tags, and reads no tags-ignore; and it reads release_stage, not
# what the functions accept. So a line of that form elsewhere while the real
# filter is written another way (a decoy), a tags-ignore, or a function
# that accepts a stage release_stage lacks can pass it while the two
# lists differ.
same_stages() (
  final='v[0-9]+.[0-9]+.[0-9]+'
  shape='^-\(([a-z]+(\|[a-z]+)*)\)\\\.\[0-9\]\+$'
  # Not the one this script sourced above.
  release_stage=
  # shellcheck source=/dev/null
  . "$2"
  [[ $release_stage =~ $shape ]] || { echo "no stages in the script"; exit; }
  want=$({
    echo "'$final'"
    for stage in ${BASH_REMATCH[1]//|/ }; do echo "'$final-$stage.[0-9]+'"; done
  } | sort)
  got=$(sed -n 's/^    tags: \[\(.*\)\]$/\1/p' "$1" | sed 's/, */\n/g' | sort)
  [ -n "$got" ] || { echo "no tag filter in the workflow"; exit; }
  if [ "$got" = "$want" ]; then echo same; exit; fi
  # diff's own code, 1 for a difference, would end the test before it says why.
  diff <(echo "$got") <(echo "$want") | grep '^[<>]' || true
)
workflow=$root/.github/workflows/release.yml forms=$root/scripts/release-version.sh
stages=$(same_stages "$workflow" "$forms")
[ "$stages" = same ] || fail "release.yml's tag filter and release-version.sh list different stages: $stages"
# The check sees a stage that only one of them has, and a list that is gone.
rc="'v[0-9]+.[0-9]+.[0-9]+-rc.[0-9]+'" dev="'v[0-9]+.[0-9]+.[0-9]+-dev.[0-9]+'"
sed "/^    tags:/s/, '[^']*-rc[^']*'//" "$workflow" >"$tmp/no-rc.yml"
sed "/^    tags:/s/\]$/, $dev]/" "$workflow" >"$tmp/dev.yml"
sed '/^    tags:/d' "$workflow" >"$tmp/none.yml"
sed '/^release_stage=/s/|rc//' "$forms" >"$tmp/no-rc.sh"
sed '/^release_stage=/s/)/|dev)/' "$forms" >"$tmp/dev.sh"
sed '/^release_stage=/d' "$forms" >"$tmp/none.sh"
[ "$(same_stages "$tmp/no-rc.yml" "$forms")" = "> $rc" ] || fail "a filter without rc passes the stage check"
[ "$(same_stages "$workflow" "$tmp/no-rc.sh")" = "< $rc" ] || fail "a release-version.sh without rc passes the stage check"
[ "$(same_stages "$tmp/dev.yml" "$forms")" = "< $dev" ] || fail "a stage only in the filter passes the stage check"
[ "$(same_stages "$workflow" "$tmp/dev.sh")" = "> $dev" ] || fail "a stage only in release-version.sh passes the stage check"
[ "$(same_stages "$tmp/none.yml" "$forms")" = "no tag filter in the workflow" ] || fail "no filter passes the stage check"
[ "$(same_stages "$workflow" "$tmp/none.sh")" = "no stages in the script" ] || fail "no stages pass the stage check"
# Every npm ci in the workflow runs no install scripts: the room plugin's
# lock holds no package that needs one.
# Comment lines are not runs.
runs=$(grep -v '^[[:space:]]*#' "$workflow" | grep 'npm ci' || true)
[ -n "$runs" ] || fail "release.yml runs no npm ci, and the plugin in the tarballs needs its build"
[ "$(grep -c 'npm ci --ignore-scripts' <<<"$runs")" -eq "$(wc -l <<<"$runs")" ] ||
  fail "release.yml runs npm ci with install scripts"
if grep -q '"hasInstallScript": true' "$root/plugin/room/package-lock.json" 2>/dev/null; then
  fail "the room plugin's lock holds a package with an install script, which the release build does not run"
fi
# Every crate holding a file with code under cfg(kani) is named on
# release.yml's KANI_CRATES line: proofs that no job names are proofs no
# job runs. grep -z reads a file as one record, so an attribute rustfmt
# wrapped over lines counts too; the pattern stops at the first closing
# bracket, so it cannot reach from one cfg item into the code after it.
kani_line=$(sed -n 's/^      KANI_CRATES: \(.*\)$/\1/p' "$workflow")
[ -n "$kani_line" ] || fail "release.yml names no KANI_CRATES"
for manifest in "$root"/crates/*/Cargo.toml; do
  dir=$(dirname "$manifest")
  name=$(sed -n 's/^name = "\(.*\)"$/\1/p' "$manifest" | head -1)
  if grep -rqzE 'cfg(_attr)?!?[[:space:]]*\([^]]*\bkani\b' "$dir/src"; then
    [[ " $kani_line " == *" $name "* ]] ||
      fail "$name holds cfg(kani) code and is not on release.yml's KANI_CRATES"
  fi
done

# stub ANSWER: a program that answers requires --json with the shell code
# ANSWER, and anything else with a word.
stub() {
  printf '#!/bin/sh\nif [ "$*" = "requires --json" ]; then %s; fi\necho obeya\n' "$1" >"$tmp/$2"
  chmod 0755 "$tmp/$2"
}
declared='{"requires":1,"apis":{"gateway":"2.0","obeya":"2.0"},"serves":{}}'
stub "echo '$declared'; exit 0" program
# A tree with no plugin/room packs as before, and the x86_64 pack says
# the plugin was left out.
said=$("$pack" v0.0.1 "$tmp/dist" x86_64 "$tmp/program" 2>&1 >/dev/null)
[ "$said" = "no plugin/room in this tree: the plugin was left out" ] ||
  fail "a pack without plugin/room does not say the plugin was left out: $said"
said=$("$pack" v0.0.1 "$tmp/dist" aarch64 "$tmp/program" 2>&1 >/dev/null)
[ -z "$said" ] || fail "the aarch64 pack speaks of the plugin: $said"
for arch in x86_64 aarch64; do
  name=tehas-obeya-v0.0.1-linux-$arch.tar.gz
  [ -f "$tmp/dist/$name" ] || fail "no $name"
  (cd "$tmp/dist" && sha256sum -c "$name.sha256" >/dev/null) || fail "$name.sha256 does not hold"
  [ "$(tar -tzf "$tmp/dist/$name")" = tehas-obeya ] || fail "$name holds more or less than tehas-obeya"
  # Read whole first: grep -q leaves a pipe at its first match, and what
  # still writes into it then fails.
  listing=$(tar -tvzf "$tmp/dist/$name")
  grep -q '^-rwxr-xr-x 0/0 ' <<<"$listing" || fail "$name: tehas-obeya is not 0755 and root's"
done
mkdir "$tmp/x"
# As industry unpacks it: the one member, by name.
tar -xzf "$tmp/dist/tehas-obeya-v0.0.1-linux-x86_64.tar.gz" -C "$tmp/x" --no-same-owner tehas-obeya
cmp -s "$tmp/program" "$tmp/x/tehas-obeya" || fail "the program is not packed as given"
left=$(cd "$tmp/dist" && printf '%s ' *)
[ "$left" = "tehas-obeya-v0.0.1-linux-aarch64.tar.gz tehas-obeya-v0.0.1-linux-aarch64.tar.gz.sha256 tehas-obeya-v0.0.1-linux-x86_64.tar.gz tehas-obeya-v0.0.1-linux-x86_64.tar.gz.sha256 tehas-obeya-v0.0.1-requires.json " ] ||
  fail "the packs are not the five files of a release: $left"
# The requires file is the program's own answer, byte for byte.
"$tmp/program" requires --json >"$tmp/declared.json"
cmp -s "$tmp/declared.json" "$tmp/dist/tehas-obeya-v0.0.1-requires.json" ||
  fail "the requires file is not the program's requires --json"
[ "$(cat "$tmp/declared.json")" = "$declared" ] || fail "the stub does not answer its declaration"
# The aarch64 pack alone writes none.
"$pack" v0.0.1 "$tmp/arm" aarch64 "$tmp/program" >/dev/null
left=$(cd "$tmp/arm" && printf '%s ' *)
[ "$left" = "tehas-obeya-v0.0.1-linux-aarch64.tar.gz tehas-obeya-v0.0.1-linux-aarch64.tar.gz.sha256 " ] ||
  fail "the aarch64 pack writes more than its two files: $left"
# The build's two fields the release workflow gives the pack; a tree
# with a plugin needs both.
export OBEYA_REPO_ID=R_kgDOtest OBEYA_COMMIT=0123456789abcdef0123456789abcdef01234567
# fake_plugin DIR [MANIFEST]: a tree with the release scripts and a fake
# room plugin, never the real one: the manifest (MANIFEST, or one naming
# no annex), the one built file it names, and what a checkout holds
# beside them that the package leaves out.
room_manifest='{"plugin":2,"spec":"2.0.0-r8","name":"room","label":"Obeya","asks":["view:room"],"views":[{"id":"room","entry":"dist/view/index.html","open":"page"}]}'
fake_plugin() {
  local room=$1/plugin/room
  mkdir -p "$1/scripts" "$room/dist/view" "$room/dist/licences" "$room/src/view" "$room/prototype" "$room/node_modules/x" "$room/tests"
  cp "$root/scripts/pack-release.sh" "$root/scripts/release-version.sh" "$1/scripts/"
  printf '%s\n' "${2:-$room_manifest}" >"$room/tehas-plugin.json"
  echo '<!doctype html><title>room</title>' >"$room/dist/view/index.html"
  local t
  for t in CRATES.txt LIBC.txt OBEYA.txt RUST.html SOLID.txt; do echo "the words of $t" >"$room/dist/licences/$t"; done
  echo 'export {};' >"$room/src/view/view.ts"
  echo '<!doctype html>' >"$room/prototype/index.html"
  echo 'module.exports = 1;' >"$room/node_modules/x/index.js"
  echo 'import "node:test";' >"$room/tests/a.test.mjs"
  echo '{}' >"$room/package.json"
}
# vouched TARBALL ANNEX: the tarball read as tehas-industry's `annex apply`
# reads an annex package (crates/service-containers/src/annex.rs,
# contents_in, and annex/vouch.rs, checked): tehas-obeya once, a regular
# file, and besides it only regular files and folders under plugin/, each
# folder a plugin named as its manifest, holding only the manifest, the
# index and dist/, its index naming every other file once, sorted by path
# as bytes, each digest holding, and its manifest claiming
# requires.annex {"obeya": ANNEX} with repo_id and a 40 hex commit. Says
# "vouched" and the plugins' names, or why not.
vouched() {
  python3 -I - "$1" "$2" <<'PY'
import hashlib, json, re, sys, tarfile

name, release = sys.argv[1:]
program, files, dirs = 0, {}, set()
with tarfile.open(name, "r:gz") as t:
    for m in t.getmembers():
        if m.name == "tehas-obeya":
            if not m.isreg():
                sys.exit("tehas-obeya is not a regular file")
            program += 1
            continue
        parts = m.name.rstrip("/").split("/")
        if parts[0] != "plugin" or any(p in ("", ".", "..") for p in parts) or "\\" in m.name:
            sys.exit(f"{m.name} is neither the program nor a plain path under plugin/")
        if m.uid or m.gid:
            sys.exit(f"{m.name} is not root's")
        if m.isdir():
            dirs.add("/".join(parts))
        elif m.isreg():
            if m.name in files:
                sys.exit(f"{m.name} twice")
            files[m.name] = t.extractfile(m).read()
        else:
            sys.exit(f"{m.name} is not a regular file or a folder")
if program != 1:
    sys.exit(f"tehas-obeya is held {program} times")
folders = sorted({p.split("/")[1] for p in list(files) + list(dirs) if p.count("/") >= 1})
for folder in folders:
    base = f"plugin/{folder}/"
    held = {p[len(base):]: b for p, b in files.items() if p.startswith(base)}
    for path in held:
        top = path.split("/")[0]
        if "/" not in path and path not in ("tehas-plugin.json", "tehas-package.sha256"):
            sys.exit(f"{base}{path} at the root")
        if "/" in path and top not in ("dist", "skills"):
            sys.exit(f"{base}{path} under {top}/")
    manifest = json.loads(held["tehas-plugin.json"])
    if manifest.get("name") != folder:
        sys.exit(f"{base}: the manifest names {manifest.get('name')}")
    annex = (manifest.get("requires") or {}).get("annex")
    if annex != {"obeya": release}:
        sys.exit(f"{base}: requires.annex is {annex}")
    if not manifest.get("repo_id") or not re.fullmatch(r"[0-9a-f]{40}", manifest.get("commit") or ""):
        sys.exit(f"{base}: no repo_id or commit")
    index = held["tehas-package.sha256"]
    if not index.endswith(b"\n"):
        sys.exit(f"{base}: the index does not end with a newline")
    lines = [l.split(b"  ", 1) for l in index[:-1].split(b"\n")]
    named = [p.decode() for _, p in lines]
    if named != sorted(named, key=str.encode) or len(set(named)) != len(named):
        sys.exit(f"{base}: the index is not sorted or names a path twice")
    if set(named) != set(held) - {"tehas-package.sha256"}:
        sys.exit(f"{base}: the index names {sorted(named)}, the folder holds {sorted(held)}")
    for digest, path in lines:
        if hashlib.sha256(held[path.decode()]).hexdigest().encode() != digest:
            sys.exit(f"{base}{path.decode()}: its digest does not hold")
print("vouched", *folders)
PY
}
# With plugin/room, every architecture's pack holds the plugin beside the
# program, and the release writes no other asset.
fake_plugin "$tmp/tree"
"$tmp/tree/scripts/pack-release.sh" v2.0.0-rc.3 "$tmp/tree-dist" x86_64 "$tmp/program" >/dev/null ||
  fail "a tree with a built plugin does not pack"
left=$(cd "$tmp/tree-dist" && printf '%s ' *)
[ "$left" = "tehas-obeya-v2.0.0-rc.3-linux-x86_64.tar.gz tehas-obeya-v2.0.0-rc.3-linux-x86_64.tar.gz.sha256 tehas-obeya-v2.0.0-rc.3-requires.json " ] ||
  fail "the x86_64 pack with a plugin is not the program's three files: $left"
"$tmp/tree/scripts/pack-release.sh" v2.0.0-rc.3 "$tmp/tree-arm" aarch64 "$tmp/program" >/dev/null
left=$(cd "$tmp/tree-arm" && printf '%s ' *)
[ "$left" = "tehas-obeya-v2.0.0-rc.3-linux-aarch64.tar.gz tehas-obeya-v2.0.0-rc.3-linux-aarch64.tar.gz.sha256 " ] ||
  fail "the aarch64 pack with a plugin writes more than its two files: $left"
# Each tarball holds the program and the built plugin alone, owned by
# root: the manifest, the index and dist/, which the host reads; no
# source, prototype, node_modules or test, even one left inside dist/.
want="plugin/ plugin/room/ plugin/room/dist/ plugin/room/dist/licences/ plugin/room/dist/licences/CRATES.txt plugin/room/dist/licences/LIBC.txt plugin/room/dist/licences/OBEYA.txt plugin/room/dist/licences/RUST.html plugin/room/dist/licences/SOLID.txt plugin/room/dist/view/ plugin/room/dist/view/index.html plugin/room/tehas-package.sha256 plugin/room/tehas-plugin.json tehas-obeya "
for pack_dir in tree-dist tree-arm; do
  tarball=$(ls "$tmp/$pack_dir"/*.tar.gz)
  (cd "$tmp/$pack_dir" && sha256sum -c "$(basename "$tarball").sha256" >/dev/null) || fail "with a plugin, $(basename "$tarball").sha256 does not hold"
  held=$(tar -tzf "$tarball" | LC_ALL=C sort | tr '\n' ' ')
  [ "$held" = "$want" ] || fail "$(basename "$tarball") holds more or less than the program and the built plugin: $held"
  listing=$(tar -tvzf "$tarball")
  grep -qv ' 0/0 ' <<<"$listing" && fail "$(basename "$tarball") holds a file not owned by root"
  grep -q '^-rwxr-xr-x 0/0 .* tehas-obeya$' <<<"$listing" || fail "$(basename "$tarball"): tehas-obeya is not 0755 and root's"
  said=$(vouched "$tarball" 2.0 2>&1) || fail "$(basename "$tarball") is not an annex package industry vouches for: $said"
  [ "$said" = "vouched room" ] || fail "$(basename "$tarball") vouches for another set: $said"
done
# As industry unpacks it: the program by name, as given.
mkdir "$tmp/y"
tar -xzf "$tmp/tree-dist/tehas-obeya-v2.0.0-rc.3-linux-x86_64.tar.gz" -C "$tmp/y" --no-same-owner
cmp -s "$tmp/program" "$tmp/y/tehas-obeya" || fail "with a plugin, the program is not packed as given"
(cd "$tmp/y/plugin/room" && sha256sum --quiet -c tehas-package.sha256) || fail "the plugin's index does not hold with sha256sum"
# The vouch check itself refuses a tarball without its claim.
python3 -I -c 'import json,sys; m=json.load(open(sys.argv[1])); del m["requires"]["annex"]; json.dump(m, open(sys.argv[1], "w"))' "$tmp/y/plugin/room/tehas-plugin.json"
tar -czf "$tmp/unclaimed.tar.gz" -C "$tmp/y" tehas-obeya plugin
vouched "$tmp/unclaimed.tar.gz" 2.0 >/dev/null 2>&1 && fail "the vouch check takes a package whose plugin claims no annex"
fake_plugin "$tmp/stray"
mkdir -p "$tmp/stray/plugin/room/dist/prototype" "$tmp/stray/plugin/room/dist/view/node_modules/y" "$tmp/stray/plugin/room/dist/tests"
touch "$tmp/stray/plugin/room/dist/prototype/index.html" "$tmp/stray/plugin/room/dist/view/node_modules/y/index.js" "$tmp/stray/plugin/room/dist/tests/a.test.mjs" \
  "$tmp/stray/plugin/room/dist/view/node_modules/.package-lock.json"
"$tmp/stray/scripts/pack-release.sh" v2.0.0-rc.3 "$tmp/stray-dist" x86_64 "$tmp/program" >/dev/null ||
  fail "a plugin with strays in dist/ does not pack"
held=$(tar -tzf "$tmp/stray-dist/tehas-obeya-v2.0.0-rc.3-linux-x86_64.tar.gz" | LC_ALL=C sort | tr '\n' ' ')
[ "$held" = "$want" ] || fail "the tarball carries a prototype, node_modules or tests from dist/: $held"
# A plugin whose manifest names a file that is not built stops the pack
# with 1, and nothing is left.
fake_plugin "$tmp/unbuilt"
rm "$tmp/unbuilt/plugin/room/dist/view/index.html"
rc=0
"$tmp/unbuilt/scripts/pack-release.sh" v2.0.0-rc.3 "$tmp/unbuilt-dist" x86_64 "$tmp/program" >/dev/null 2>&1 || rc=$?
[ "$rc" -eq 1 ] || fail "a plugin whose named entry is not built packs with $rc, not 1"
[ ! -e "$tmp/unbuilt-dist" ] || fail "a pack refused for an unbuilt plugin leaves files"
# refused NAME SAID [ARCH]: the pack of the tree tmp/NAME (x86_64 unless
# ARCH) stops with 1 and one line holding SAID, and leaves nothing.
refused() {
  local rc=0 said
  said=$("$tmp/$1/scripts/pack-release.sh" v2.0.0-rc.3 "$tmp/$1-dist" "${3:-x86_64}" "$tmp/program" 2>&1 >/dev/null) || rc=$?
  [ "$rc" -eq 1 ] || fail "$1: the pack ends with $rc, not 1"
  [ "$(wc -l <<<"$said")" -eq 1 ] && [[ $said == *"$2"* ]] || fail "$1: the refusal is not one line naming $2: $said"
  [ ! -e "$tmp/$1-dist" ] || fail "$1: a refused pack leaves files"
}
# A named file the package would leave out, under a tests, prototype or
# node_modules folder of dist/, is refused: the package is what is checked.
fake_plugin "$tmp/dropped" "${room_manifest/dist\/view\/index.html/dist/view/tests/index.html}"
mkdir -p "$tmp/dropped/plugin/room/dist/view/tests"
echo '<!doctype html>' >"$tmp/dropped/plugin/room/dist/view/tests/index.html"
refused dropped dist/view/tests/index.html
# A package without one of the licence texts is not made.
for text in CRATES.txt LIBC.txt OBEYA.txt RUST.html SOLID.txt; do
  fake_plugin "$tmp/no-$text"
  rm "$tmp/no-$text/plugin/room/dist/licences/$text"
  refused "no-$text" "dist/licences/$text"
done
# A link anywhere under dist/, or dist/ itself a link, is refused, and so
# is anything not a regular file or a folder: the package holds those alone.
fake_plugin "$tmp/linkfile"
ln -s /etc/passwd "$tmp/linkfile/plugin/room/dist/view/passwd"
refused linkfile dist/view/passwd
fake_plugin "$tmp/linkentry"
mv "$tmp/linkentry/plugin/room/dist/view/index.html" "$tmp/linkentry/plugin/room/dist/view/real.html"
ln -s real.html "$tmp/linkentry/plugin/room/dist/view/index.html"
refused linkentry dist/view/index.html
fake_plugin "$tmp/linkdir"
ln -s /etc "$tmp/linkdir/plugin/room/dist/etc"
refused linkdir dist/etc
fake_plugin "$tmp/linkleft"
mkdir -p "$tmp/linkleft/plugin/room/dist/node_modules"
ln -s /etc "$tmp/linkleft/plugin/room/dist/node_modules/etc"
refused linkleft dist/node_modules/etc
fake_plugin "$tmp/linkdist"
mv "$tmp/linkdist/plugin/room/dist" "$tmp/linkdist/plugin/room/built"
ln -s built "$tmp/linkdist/plugin/room/dist"
refused linkdist plugin/room/dist
fake_plugin "$tmp/fifo"
mkfifo "$tmp/fifo/plugin/room/dist/view/pipe"
refused fifo dist/view/pipe
fake_plugin "$tmp/socket"
python3 -I -c 'import socket, sys; socket.socket(socket.AF_UNIX).bind(sys.argv[1])' "$tmp/socket/plugin/room/dist/sock"
refused socket dist/sock
# A dot file or a dot folder in what the package carries is refused, not
# left out; one inside a left out folder is never read.
fake_plugin "$tmp/dotfile"
echo 'SECRET=1' >"$tmp/dotfile/plugin/room/dist/.env"
refused dotfile dist/.env
fake_plugin "$tmp/dotdir"
mkdir -p "$tmp/dotdir/plugin/room/dist/view/.cache"
touch "$tmp/dotdir/plugin/room/dist/view/.cache/x"
refused dotdir dist/view/.cache
# A path the manifest gives that is not under dist/, a skill's or a
# module's source among them, or that climbs or is absolute, is refused:
# the package carries dist/ alone.
n=0
for extra in '"skills":["skills/plan/SKILL.md"]' '"wasm":{"m":{"path":"dist/view/index.html","source":"src/m/"}}' \
  '"driver":"/etc/passwd"' '"driver":"../dist/view/index.html"' '"driver":"dist/view/../view/index.html"'; do
  n=$((n + 1))
  fake_plugin "$tmp/path$n" "${room_manifest%\}},$extra}"
  # The refusal names the last path value of EXTRA.
  value=${extra%\"*}
  refused "path$n" "${value##*\"}"
done
# The claim and the build's two fields are the release's alone: a source
# manifest naming one is refused.
fake_plugin "$tmp/srcrepo" "${room_manifest%\}},\"repo_id\":\"R_x\"}"
refused srcrepo repo_id
fake_plugin "$tmp/srccommit" "${room_manifest%\}},\"commit\":\"$OBEYA_COMMIT\"}"
refused srccommit commit
fake_plugin "$tmp/srcannex" "${room_manifest%\}},\"requires\":{\"annex\":{\"obeya\":\"2.0\"}}}"
refused srcannex requires.annex
# A tree with a plugin and no repository id or commit, or a malformed
# one, is refused in either architecture, before anything is written.
fake_plugin "$tmp/nobuild"
for arch in x86_64 aarch64; do
  OBEYA_REPO_ID='' refused nobuild OBEYA_REPO_ID "$arch"
  OBEYA_REPO_ID=$'R_x\nR_y' refused nobuild OBEYA_REPO_ID "$arch"
  OBEYA_COMMIT='' refused nobuild OBEYA_COMMIT "$arch"
  OBEYA_COMMIT=0123456789ABCDEF0123456789ABCDEF01234567 refused nobuild OBEYA_COMMIT "$arch"
  OBEYA_COMMIT=0123456 refused nobuild OBEYA_COMMIT "$arch"
done
# manifest TARBALL: the requires, repo_id and commit of the manifest
# packed in TARBALL.
manifest() { tar -xOzf "$1" plugin/room/tehas-plugin.json | python3 -I -c 'import json, sys; m = json.load(sys.stdin); print(json.dumps([m.get("requires"), m.get("repo_id"), m.get("commit")], sort_keys=True))'; }
# The packed manifest claims the annex the tag is, as <major>.<minor>, a
# release candidate's included, with the build's two fields; a source
# that needs the same obeya, with other parts beside it, packs with those
# kept.
build="\"$OBEYA_REPO_ID\", \"$OBEYA_COMMIT\""
said=$(manifest "$tmp/tree-dist/tehas-obeya-v2.0.0-rc.3-linux-x86_64.tar.gz")
[ "$said" = "[{\"annex\": {\"obeya\": \"2.0\"}}, $build]" ] || fail "the packed manifest of v2.0.0-rc.3 is not its claim: $said"
[ "$(manifest "$tmp/tree-arm/tehas-obeya-v2.0.0-rc.3-linux-aarch64.tar.gz")" = "$said" ] ||
  fail "the aarch64 tarball's manifest is not the x86_64 one's"
"$tmp/tree/scripts/pack-release.sh" v0.3.1 "$tmp/final-dist" x86_64 "$tmp/program" >/dev/null
said=$(manifest "$tmp/final-dist/tehas-obeya-v0.3.1-linux-x86_64.tar.gz")
[ "$said" = "[{\"annex\": {\"obeya\": \"0.3\"}}, $build]" ] || fail "the packed manifest of v0.3.1 does not claim 0.3: $said"
fake_plugin "$tmp/same" "${room_manifest%\}},\"requires\":{\"industry\":\"2.1\",\"obeya\":\"2.0\"}}"
"$tmp/same/scripts/pack-release.sh" v2.0.0-rc.3 "$tmp/same-dist" x86_64 "$tmp/program" >/dev/null ||
  fail "a manifest that needs obeya 2.0 is refused for v2.0.0-rc.3"
said=$(manifest "$tmp/same-dist/tehas-obeya-v2.0.0-rc.3-linux-x86_64.tar.gz")
[ "$said" = "[{\"annex\": {\"obeya\": \"2.0\"}, \"industry\": \"2.1\", \"obeya\": \"2.0\"}, $build]" ] ||
  fail "the packed manifest does not keep the other parts it requires: $said"
# A source that needs another obeya, a three part value or a prerelease
# tail stops the pack with 1 and one sentence, and nothing is left.
for wrong in 2.1 2.0.0 2.0-rc.3 3.0; do
  fake_plugin "$tmp/wrong" "${room_manifest%\}},\"requires\":{\"obeya\":\"$wrong\"}}"
  rm -rf "$tmp/wrong-dist"
  rc=0
  said=$("$tmp/wrong/scripts/pack-release.sh" v2.0.0-rc.3 "$tmp/wrong-dist" x86_64 "$tmp/program" 2>&1 >/dev/null) || rc=$?
  [ "$rc" -eq 1 ] || fail "a manifest claiming requires.obeya $wrong packs v2.0.0-rc.3 with $rc, not 1"
  [ "$(wc -l <<<"$said")" -eq 1 ] && [[ $said == *"$wrong"* ]] ||
    fail "the refusal of requires.obeya $wrong is not one line naming it: $said"
  [ ! -e "$tmp/wrong-dist" ] || fail "a pack refused for requires.obeya $wrong leaves files"
done

# A program that fails, says nothing, or says anything but one line
# starting {"requires":1, stops the x86_64 pack with 1, and no requires
# file is left.
for answer in "echo '$declared'; exit 3" "exit 0" "echo '{\"requires\":2,\"apis\":{},\"serves\":{}}'; exit 0" \
  "echo ' $declared'; exit 0" "echo '$declared'; echo '$declared'; exit 0" "printf '%s' '$declared'; exit 0" \
  "echo; echo '$declared'; exit 0" "printf '%s\nx' '$declared'; exit 0"; do
  stub "$answer" bad
  rm -rf "$tmp/bad-dist"
  rc=0
  "$pack" v0.0.1 "$tmp/bad-dist" x86_64 "$tmp/bad" >/dev/null 2>&1 || rc=$?
  [ "$rc" -eq 1 ] || fail "a program answering requires --json with: $answer packs with $rc, not 1"
  [ ! -e "$tmp/bad-dist/tehas-obeya-v0.0.1-requires.json" ] || fail "a requires file is left after: $answer"
done

"$pack" v0.0.1-alpha.2 "$tmp/alpha" x86_64 "$tmp/program" >/dev/null 2>&1 ||
  fail "an alpha tag is refused"
"$pack" v0.0.1-beta.1 "$tmp/beta" x86_64 "$tmp/program" >/dev/null 2>&1 ||
  fail "a beta tag is refused"
[ -f "$tmp/beta/tehas-obeya-v0.0.1-beta.1-linux-x86_64.tar.gz" ] || fail "a beta tag packs under another name"
if "$pack" v0.0.1-beta "$tmp/y" x86_64 "$tmp/program" 2>/dev/null; then
  fail "a beta tag without its number was packed"
fi
"$pack" v0.0.1-rc.1 "$tmp/rc" x86_64 "$tmp/program" >/dev/null 2>&1 ||
  fail "a release candidate tag is refused"
[ -f "$tmp/rc/tehas-obeya-v0.0.1-rc.1-linux-x86_64.tar.gz" ] || fail "a release candidate tag packs under another name"
for t in v0.0.1-rc v0.0.1-dev.1; do
  if "$pack" "$t" "$tmp/y" x86_64 "$tmp/program" 2>/dev/null; then fail "$t was packed"; fi
done
if "$pack" 0.0.1 "$tmp/y" x86_64 "$tmp/program" 2>/dev/null; then
  fail "a tag without v was packed"
fi
if "$pack" v0.0.1 "$tmp/y" i686 "$tmp/program" 2>/dev/null; then
  fail "an architecture other than x86_64 and aarch64 was packed"
fi
if "$pack" v0.0.1 "$tmp/y" x86_64 "$tmp/none" 2>/dev/null; then
  fail "a pack without a program was made"
fi
if "$pack" v0.0.1 "$tmp/y" x86_64 2>/dev/null; then
  fail "a pack was made from too few arguments"
fi

if command -v minisign >/dev/null; then
  minisign -G -W -f -p "$tmp/key.pub" -s "$tmp/key.sec" >/dev/null
  env -u OBEYA_MINISIGN_PASSWORD "$root/scripts/sign-release.sh" v0.0.1 "$tmp/dist" "$tmp/key.sec" "$tmp/key.pub" >/dev/null
  for name in tehas-obeya-v0.0.1-linux-x86_64.tar.gz tehas-obeya-v0.0.1-linux-aarch64.tar.gz tehas-obeya-v0.0.1-requires.json; do
    [ -f "$tmp/dist/$name.minisig" ] || fail "$name.minisig is not there after signing"
    said=$(minisign -V -p "$tmp/key.pub" -m "$tmp/dist/$name") && grep -qx "Trusted comment: tehas-obeya v0.0.1 $name" <<<"$said" ||
      fail "$name.minisig does not carry the trusted comment industry checks"
  done
  # A tarball that carries the plugin is signed as any other.
  "$root/scripts/sign-release.sh" v2.0.0-rc.3 "$tmp/tree-dist" "$tmp/key.sec" "$tmp/key.pub" >/dev/null
  name=tehas-obeya-v2.0.0-rc.3-linux-x86_64.tar.gz
  said=$(minisign -V -p "$tmp/key.pub" -m "$tmp/tree-dist/$name") && grep -qx "Trusted comment: tehas-obeya v2.0.0-rc.3 $name" <<<"$said" ||
    fail "$name.minisig does not carry the trusted comment industry checks"
  # A release without its requires file is not signed.
  if "$root/scripts/sign-release.sh" v0.0.1 "$tmp/arm" "$tmp/key.sec" "$tmp/key.pub" >/dev/null 2>&1; then
    fail "a release without its requires file was signed"
  fi
  minisign -G -W -f -p "$tmp/other.pub" -s "$tmp/other.sec" >/dev/null
  if "$root/scripts/sign-release.sh" v0.0.1 "$tmp/dist" "$tmp/key.sec" "$tmp/other.pub" >/dev/null 2>&1; then
    fail "a signature was taken as good with another public key"
  fi
  # A key with a password signs with it from the environment, and never
  # without it or with another.
  printf 'test-pass\ntest-pass\n' | minisign -G -f -p "$tmp/pw.pub" -s "$tmp/pw.sec" >/dev/null 2>&1
  OBEYA_MINISIGN_PASSWORD=test-pass "$root/scripts/sign-release.sh" v0.0.1-beta.1 "$tmp/beta" "$tmp/pw.sec" "$tmp/pw.pub" >/dev/null 2>&1 ||
    fail "a key with a password did not sign with it"
  if OBEYA_MINISIGN_PASSWORD=wrong "$root/scripts/sign-release.sh" v0.0.1-beta.1 "$tmp/beta" "$tmp/pw.sec" "$tmp/pw.pub" >/dev/null 2>&1; then
    fail "a key signed with a wrong password"
  fi
  if env -u OBEYA_MINISIGN_PASSWORD "$root/scripts/sign-release.sh" v0.0.1-beta.1 "$tmp/beta" "$tmp/pw.sec" "$tmp/pw.pub" >/dev/null 2>&1; then
    fail "a key with a password signed without it"
  fi
  echo "pack-release: packs and signatures hold"
else
  echo "pack-release: packs hold; minisign is not on PATH, so signing was not tried"
fi
python3 -I "$root/scripts/licences_test.py" 2>&1 || fail "scripts/licences_test.py"
"$root/scripts/release-jobs_test.sh"
