#!/usr/bin/env bash
# The release's own checks, run by the gate and by the release workflow
# before it signs: a pack holds the program alone, at the top, executable
# and owned by root, with a hash that holds, and bad arguments are refused.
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
for t in v1.0.0 v1.0.0-alpha.1 v1.0.0-alpha.12 v1.0.0-beta.12; do release_tag "$t" || fail "$t is not taken as a release tag"; done
for t in 1.0.0 v1.0.0-rc.1 v1.0.0-alpha v1.0.0-alphax.1 v1.0.0-alpha.1x v1.0.0-beta v1.0.0-betax.1 v1.0.0-beta.1x v1.0; do
  if release_tag "$t"; then fail "$t is taken as a release tag"; fi
done
release_version 1.0.0-beta.1 || fail "1.0.0-beta.1 is not taken as a version"
if release_version v1.0.0; then fail "a version is taken with its v"; fi
{ prerelease v1.0.0-beta.1 && prerelease 1.0.0-alpha.2; } || fail "an alpha or a beta is not a pre-release"
if prerelease v1.0.0; then fail "a final is taken as a pre-release"; fi
[ "$(cd "$root" && crate_version)" = "$(sed -n 's/^version = "\(.*\)"$/\1/p' "$root/crates/obeya/Cargo.toml" | head -1)" ] ||
  fail "crate_version does not read crates/obeya's version"
# Which tehas check runs: an alpha's kit, or one on the v2 branch, may be
# unsigned; a beta's or a final's never.
vendored() (
  python3() { echo "$*"; }
  cd "$(mktemp -d)" && mkdir -p vendor/tehas && echo "$1" >vendor/tehas/MANIFEST && shift
  check_vendored "$@"
)
[ "$(vendored unsigned 1.0.0-alpha.1 "" --again)" = "scripts/tehas.py check --branch --again" ] || fail "an alpha's unsigned kit is not checked by its commit"
[ "$(vendored unsigned 1.0.0-beta.1 "")" = "scripts/tehas.py check" ] || fail "a beta's unsigned kit is let through"
[ "$(vendored unsigned 1.0.0 main)" = "scripts/tehas.py check" ] || fail "a final's unsigned kit is let through"
[ "$(vendored unsigned 1.0.0 refactor/coding-standard-v2)" = "scripts/tehas.py check --branch" ] || fail "the v2 branch's kit is not checked by its commit"
[ "$(vendored "release v2.0.0" 1.0.0-alpha.1 "")" = "scripts/tehas.py check" ] || fail "an alpha's signed kit is not checked as signed"

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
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
if "$root/scripts/pack-release.sh" v0.0.1-rc.1 "$tmp/y" x86_64 "$tmp/program" 2>/dev/null; then
  fail "a release candidate tag is taken"
fi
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
