#!/usr/bin/env bash
# The release's own checks, run by the gate and by the release workflow
# before it signs: the version and tag forms, which tehas check a version's
# kit gets, that release.yml's tag filter lists the stages that
# release-version.sh does (within the limits written at same_stages), and
# that a pack holds the program alone, at the top, executable and owned by
# root, with a hash that holds, and bad arguments are refused.
# With minisign on PATH it also signs a pack with a throwaway key made in a
# temporary directory, removed after, and checks the trusted comment.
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

printf '#!/bin/sh\necho obeya\n' >"$tmp/program"
"$root/scripts/pack-release.sh" v0.0.1 "$tmp/dist" x86_64 "$tmp/program" >/dev/null
"$root/scripts/pack-release.sh" v0.0.1 "$tmp/dist" aarch64 "$tmp/program" >/dev/null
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
[ "$left" = "tehas-obeya-v0.0.1-linux-aarch64.tar.gz tehas-obeya-v0.0.1-linux-aarch64.tar.gz.sha256 tehas-obeya-v0.0.1-linux-x86_64.tar.gz tehas-obeya-v0.0.1-linux-x86_64.tar.gz.sha256 " ] ||
  fail "the packs are not the four files of a release: $left"

"$root/scripts/pack-release.sh" v0.0.1-alpha.2 "$tmp/alpha" x86_64 "$tmp/program" >/dev/null ||
  fail "an alpha tag is refused"
"$root/scripts/pack-release.sh" v0.0.1-beta.1 "$tmp/beta" x86_64 "$tmp/program" >/dev/null ||
  fail "a beta tag is refused"
[ -f "$tmp/beta/tehas-obeya-v0.0.1-beta.1-linux-x86_64.tar.gz" ] || fail "a beta tag packs under another name"
if "$root/scripts/pack-release.sh" v0.0.1-beta "$tmp/y" x86_64 "$tmp/program" 2>/dev/null; then
  fail "a beta tag without its number was packed"
fi
"$root/scripts/pack-release.sh" v0.0.1-rc.1 "$tmp/rc" x86_64 "$tmp/program" >/dev/null ||
  fail "a release candidate tag is refused"
[ -f "$tmp/rc/tehas-obeya-v0.0.1-rc.1-linux-x86_64.tar.gz" ] || fail "a release candidate tag packs under another name"
for t in v0.0.1-rc v0.0.1-dev.1; do
  if "$root/scripts/pack-release.sh" "$t" "$tmp/y" x86_64 "$tmp/program" 2>/dev/null; then fail "$t was packed"; fi
done
if "$root/scripts/pack-release.sh" 0.0.1 "$tmp/y" x86_64 "$tmp/program" 2>/dev/null; then
  fail "a tag without v was packed"
fi
if "$root/scripts/pack-release.sh" v0.0.1 "$tmp/y" i686 "$tmp/program" 2>/dev/null; then
  fail "an architecture other than x86_64 and aarch64 was packed"
fi
if "$root/scripts/pack-release.sh" v0.0.1 "$tmp/y" x86_64 "$tmp/none" 2>/dev/null; then
  fail "a pack without a program was made"
fi
if "$root/scripts/pack-release.sh" v0.0.1 "$tmp/y" x86_64 2>/dev/null; then
  fail "a pack was made from too few arguments"
fi

if command -v minisign >/dev/null; then
  minisign -G -W -f -p "$tmp/key.pub" -s "$tmp/key.sec" >/dev/null
  env -u OBEYA_MINISIGN_PASSWORD "$root/scripts/sign-release.sh" v0.0.1 "$tmp/dist" "$tmp/key.sec" "$tmp/key.pub" >/dev/null
  for arch in x86_64 aarch64; do
    name=tehas-obeya-v0.0.1-linux-$arch.tar.gz
    [ -f "$tmp/dist/$name.minisig" ] || fail "$name.minisig is not there after signing"
    minisign -V -p "$tmp/key.pub" -m "$tmp/dist/$name" | grep -qx "Trusted comment: tehas-obeya v0.0.1 $name" ||
      fail "$name.minisig does not carry the trusted comment industry checks"
  done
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
