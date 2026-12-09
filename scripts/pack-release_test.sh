#!/usr/bin/env bash
# The release's own checks, run by the gate and by the release workflow
# before it signs: the version and tag forms, which tehas check a version's
# kit gets, which stages may be released without the Kani proofs, that
# every crate holding cfg(kani) code is named on release.yml's KANI_CRATES
# line, that release.yml's tag filter lists the stages that
# release-version.sh does (within the limits written at same_stages), and
# that a pack holds the program alone, at the top, executable and owned by
# root, with a hash that holds, that the x86_64 pack writes the program's
# own requires --json and the aarch64 pack none, and bad arguments are
# refused; that the x86_64 pack of a tree with a fake room plugin writes
# tehas-obeya-TAG-plugin.tgz, the built plugin alone with requires.obeya
# set to the tag's <major>.<minor>, refuses another claim, and that a tree
# without plugin/room packs as before and says so. With minisign on PATH it
# also signs the packs, the requires file and the plugin asset with a
# throwaway key made in a temporary directory, removed after, and checks
# each trusted comment.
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
# The release job holds the signing secrets, so every npm ci in the
# workflow runs no install scripts: the room plugin's lock holds no
# package that needs one.
# Comment lines are not runs.
runs=$(grep -v '^[[:space:]]*#' "$workflow" | grep 'npm ci' || true)
[ -n "$runs" ] || fail "release.yml runs no npm ci, and the plugin asset needs its build"
[ "$(grep -c 'npm ci --ignore-scripts' <<<"$runs")" -eq "$(wc -l <<<"$runs")" ] ||
  fail "release.yml runs npm ci with install scripts in the job that holds the release secrets"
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
  tar -tvzf "$tmp/dist/$name" | grep -q '^-rwxr-xr-x 0/0 ' || fail "$name: tehas-obeya is not 0755 and root's"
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
# fake_plugin DIR [MANIFEST]: a tree with the release scripts and a fake
# room plugin, never the real one: the manifest (MANIFEST, or one naming
# no annex), the one built file it names, and what a checkout holds
# beside them that the asset leaves out.
room_manifest='{"plugin":2,"spec":"2.0.0-r8","name":"room","label":"Obeya","asks":["view:room"],"views":[{"id":"room","entry":"dist/view/index.html","open":"page"}]}'
fake_plugin() {
  local room=$1/plugin/room
  mkdir -p "$1/scripts" "$room/dist/view" "$room/src/view" "$room/prototype" "$room/node_modules/x" "$room/tests"
  cp "$root/scripts/pack-release.sh" "$root/scripts/release-version.sh" "$1/scripts/"
  printf '%s\n' "${2:-$room_manifest}" >"$room/tehas-plugin.json"
  echo '<!doctype html><title>room</title>' >"$room/dist/view/index.html"
  echo 'export {};' >"$room/src/view/view.ts"
  echo '<!doctype html>' >"$room/prototype/index.html"
  echo 'module.exports = 1;' >"$room/node_modules/x/index.js"
  echo 'import "node:test";' >"$room/tests/a.test.mjs"
  echo '{}' >"$room/package.json"
}
# With plugin/room, the x86_64 pack writes the plugin asset beside the
# program tarball, and the program tarball stays as before; the aarch64
# pack writes no plugin asset.
fake_plugin "$tmp/tree"
"$tmp/tree/scripts/pack-release.sh" v2.0.0-rc.2 "$tmp/tree-dist" x86_64 "$tmp/program" >/dev/null ||
  fail "a tree with a built plugin does not pack"
left=$(cd "$tmp/tree-dist" && printf '%s ' *)
[ "$left" = "tehas-obeya-v2.0.0-rc.2-linux-x86_64.tar.gz tehas-obeya-v2.0.0-rc.2-linux-x86_64.tar.gz.sha256 tehas-obeya-v2.0.0-rc.2-plugin.tgz tehas-obeya-v2.0.0-rc.2-requires.json " ] ||
  fail "the x86_64 pack with a plugin is not the program's three files and the plugin asset: $left"
name=tehas-obeya-v2.0.0-rc.2-linux-x86_64.tar.gz
[ "$(tar -tzf "$tmp/tree-dist/$name")" = tehas-obeya ] || fail "with a plugin, $name holds more or less than tehas-obeya"
(cd "$tmp/tree-dist" && sha256sum -c "$name.sha256" >/dev/null) || fail "with a plugin, $name.sha256 does not hold"
"$tmp/tree/scripts/pack-release.sh" v2.0.0-rc.2 "$tmp/tree-arm" aarch64 "$tmp/program" >/dev/null
left=$(cd "$tmp/tree-arm" && printf '%s ' *)
[ "$left" = "tehas-obeya-v2.0.0-rc.2-linux-aarch64.tar.gz tehas-obeya-v2.0.0-rc.2-linux-aarch64.tar.gz.sha256 " ] ||
  fail "the aarch64 pack with a plugin writes more than its two files: $left"
# The asset holds the built plugin alone, owned by root: the manifest and
# dist/, which the host reads; no source, prototype, node_modules or test,
# even one left inside dist/.
asset=$tmp/tree-dist/tehas-obeya-v2.0.0-rc.2-plugin.tgz
held=$(tar -tzf "$asset" | LC_ALL=C sort | tr '\n' ' ')
[ "$held" = "dist/ dist/view/ dist/view/index.html tehas-plugin.json " ] ||
  fail "the plugin asset holds more or less than the built plugin: $held"
tar -tvzf "$asset" | grep -qv ' 0/0 ' && fail "the plugin asset holds a file not owned by root"
fake_plugin "$tmp/stray"
mkdir -p "$tmp/stray/plugin/room/dist/prototype" "$tmp/stray/plugin/room/dist/view/node_modules/y" "$tmp/stray/plugin/room/dist/tests"
touch "$tmp/stray/plugin/room/dist/prototype/index.html" "$tmp/stray/plugin/room/dist/view/node_modules/y/index.js" "$tmp/stray/plugin/room/dist/tests/a.test.mjs" \
  "$tmp/stray/plugin/room/dist/view/node_modules/.package-lock.json"
"$tmp/stray/scripts/pack-release.sh" v2.0.0-rc.2 "$tmp/stray-dist" x86_64 "$tmp/program" >/dev/null ||
  fail "a plugin with strays in dist/ does not pack"
held=$(tar -tzf "$tmp/stray-dist/tehas-obeya-v2.0.0-rc.2-plugin.tgz" | LC_ALL=C sort | tr '\n' ' ')
[ "$held" = "dist/ dist/view/ dist/view/index.html tehas-plugin.json " ] ||
  fail "the plugin asset carries a prototype, node_modules or tests from dist/: $held"
# A plugin whose manifest names a file that is not built stops the pack
# with 1, and nothing is left.
fake_plugin "$tmp/unbuilt"
rm "$tmp/unbuilt/plugin/room/dist/view/index.html"
rc=0
"$tmp/unbuilt/scripts/pack-release.sh" v2.0.0-rc.2 "$tmp/unbuilt-dist" x86_64 "$tmp/program" >/dev/null 2>&1 || rc=$?
[ "$rc" -eq 1 ] || fail "a plugin whose named entry is not built packs with $rc, not 1"
[ ! -e "$tmp/unbuilt-dist" ] || fail "a pack refused for an unbuilt plugin leaves files"
# refused NAME SAID: the x86_64 pack of the tree tmp/NAME stops with 1 and
# one line holding SAID, and leaves nothing.
refused() {
  local rc=0 said
  said=$("$tmp/$1/scripts/pack-release.sh" v2.0.0-rc.2 "$tmp/$1-dist" x86_64 "$tmp/program" 2>&1 >/dev/null) || rc=$?
  [ "$rc" -eq 1 ] || fail "$1: the pack ends with $rc, not 1"
  [ "$(wc -l <<<"$said")" -eq 1 ] && [[ $said == *"$2"* ]] || fail "$1: the refusal is not one line naming $2: $said"
  [ ! -e "$tmp/$1-dist" ] || fail "$1: a refused pack leaves files"
}
# A named file the asset would leave out, under a tests, prototype or
# node_modules folder of dist/, is refused: the asset is what is checked.
fake_plugin "$tmp/dropped" "${room_manifest/dist\/view\/index.html/dist/view/tests/index.html}"
mkdir -p "$tmp/dropped/plugin/room/dist/view/tests"
echo '<!doctype html>' >"$tmp/dropped/plugin/room/dist/view/tests/index.html"
refused dropped dist/view/tests/index.html
# A link anywhere under dist/, or dist/ itself a link, is refused, and so
# is anything not a regular file or a folder: the asset holds those alone.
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
# A dot file or a dot folder in what the asset carries is refused, not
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
# the asset carries dist/ alone.
n=0
for extra in '"skills":["skills/plan/SKILL.md"]' '"wasm":{"m":{"path":"dist/view/index.html","source":"src/m/"}}' \
  '"driver":"/etc/passwd"' '"driver":"../dist/view/index.html"' '"driver":"dist/view/../view/index.html"'; do
  n=$((n + 1))
  fake_plugin "$tmp/path$n" "${room_manifest%\}},$extra}"
  # The refusal names the last path value of EXTRA.
  value=${extra%\"*}
  refused "path$n" "${value##*\"}"
done
# A pack into a DIST that holds a plugin asset of the same tag, and its
# signature, from an earlier run, removes both first: a tree without the
# plugin, or a refused one, leaves no stale asset to be signed.
"$tmp/tree/scripts/pack-release.sh" v2.0.0-rc.2 "$tmp/rerun" x86_64 "$tmp/program" >/dev/null
touch "$tmp/rerun/tehas-obeya-v2.0.0-rc.2-plugin.tgz.minisig"
"$pack" v2.0.0-rc.2 "$tmp/rerun" x86_64 "$tmp/program" >/dev/null 2>&1
[ ! -e "$tmp/rerun/tehas-obeya-v2.0.0-rc.2-plugin.tgz" ] && [ ! -e "$tmp/rerun/tehas-obeya-v2.0.0-rc.2-plugin.tgz.minisig" ] ||
  fail "a rerun without the plugin keeps the earlier plugin asset or its signature"
# claim ASSET: the requires object of the manifest packed in ASSET.
claim() { tar -xOzf "$1" tehas-plugin.json | python3 -I -c 'import json, sys; print(json.dumps(json.load(sys.stdin).get("requires"), sort_keys=True))'; }
# The packed manifest claims the annex the tag is, as <major>.<minor>, a
# release candidate's included; a source that claims the same value, with
# other parts beside it, packs with those kept.
[ "$(claim "$asset")" = '{"obeya": "2.0"}' ] ||
  fail "the packed manifest of v2.0.0-rc.2 does not claim requires.obeya 2.0: $(claim "$asset")"
"$tmp/tree/scripts/pack-release.sh" v0.3.1 "$tmp/final-dist" x86_64 "$tmp/program" >/dev/null
[ "$(claim "$tmp/final-dist/tehas-obeya-v0.3.1-plugin.tgz")" = '{"obeya": "0.3"}' ] ||
  fail "the packed manifest of v0.3.1 does not claim requires.obeya 0.3"
fake_plugin "$tmp/same" "${room_manifest%\}},\"requires\":{\"industry\":\"2.1\",\"obeya\":\"2.0\"}}"
"$tmp/same/scripts/pack-release.sh" v2.0.0-rc.2 "$tmp/same-dist" x86_64 "$tmp/program" >/dev/null ||
  fail "a manifest that already claims requires.obeya 2.0 is refused for v2.0.0-rc.2"
[ "$(claim "$tmp/same-dist/tehas-obeya-v2.0.0-rc.2-plugin.tgz")" = '{"industry": "2.1", "obeya": "2.0"}' ] ||
  fail "the packed manifest does not keep the other parts it requires"
# A source that claims another annex, a three part value or a prerelease
# tail stops the pack with 1 and one sentence, and nothing is left.
for wrong in 2.1 2.0.0 2.0-rc.2 3.0; do
  fake_plugin "$tmp/wrong" "${room_manifest%\}},\"requires\":{\"obeya\":\"$wrong\"}}"
  rm -rf "$tmp/wrong-dist"
  rc=0
  said=$("$tmp/wrong/scripts/pack-release.sh" v2.0.0-rc.2 "$tmp/wrong-dist" x86_64 "$tmp/program" 2>&1 >/dev/null) || rc=$?
  [ "$rc" -eq 1 ] || fail "a manifest claiming requires.obeya $wrong packs v2.0.0-rc.2 with $rc, not 1"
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
    minisign -V -p "$tmp/key.pub" -m "$tmp/dist/$name" | grep -qx "Trusted comment: tehas-obeya v0.0.1 $name" ||
      fail "$name.minisig does not carry the trusted comment industry checks"
  done
  # The plugin asset is signed as the tarballs are, with the same key and
  # the same trusted comment form.
  "$root/scripts/sign-release.sh" v2.0.0-rc.2 "$tmp/tree-dist" "$tmp/key.sec" "$tmp/key.pub" >/dev/null
  name=tehas-obeya-v2.0.0-rc.2-plugin.tgz
  minisign -V -p "$tmp/key.pub" -m "$tmp/tree-dist/$name" | grep -qx "Trusted comment: tehas-obeya v2.0.0-rc.2 $name" ||
    fail "$name.minisig does not carry the trusted comment the tarballs carry"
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
