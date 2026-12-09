#!/usr/bin/env bash
# Sign each tarball of a release, its requires file, and its plugin asset
# tehas-obeya-<tag>-plugin.tgz when there is one, with Obeya's key,
# and check each signature with the public half before anything is
# published.
#
#   scripts/sign-release.sh TAG DIST SECRET_KEY_FILE PUBLIC_KEY_FILE
#
# Each signature's trusted comment is "tehas-obeya <tag> <file>", <file>
# the full file name (tehas-obeya-<tag>-requires.json for the requires
# file), which tehas-industry's `industry annex apply obeya` checks, so a
# signed file of another tag or of another product is refused. The key's
# password is read from OBEYA_MINISIGN_PASSWORD in the environment, never
# from an argument; without it only a key with no password signs (the
# release workflow always gives one).
# Needs minisign on PATH.
#
# Exit: 0 signed, 64 a bad argument, 1 a failure.
set -euo pipefail

[ $# -eq 4 ] || { sed -n '2,18p' "$0" >&2; exit 64; }
tag=$1 dist=$2 secret=$3 public=$4
# shellcheck source=scripts/release-version.sh
. "$(dirname "$(readlink -f "$0")")/release-version.sh"
release_tag "$tag" || { echo "not a release tag: $tag" >&2; exit 64; }
[ -s "$secret" ] || { echo "no secret key in $secret" >&2; exit 1; }
[ -s "$public" ] || { echo "no public key in $public" >&2; exit 1; }
shopt -s nullglob
tarballs=("$dist"/tehas-obeya-"$tag"-linux-*.tar.gz)
[ ${#tarballs[@]} -gt 0 ] || { echo "no tarball of $tag in $dist" >&2; exit 1; }
requires=$dist/tehas-obeya-$tag-requires.json
[ -s "$requires" ] || { echo "no requires file of $tag in $dist" >&2; exit 1; }
# The room plugin's asset, when the release carries one.
plugins=()
[ ! -e "$dist/tehas-obeya-$tag-plugin.tgz" ] || plugins=("$dist/tehas-obeya-$tag-plugin.tgz")
for f in "${tarballs[@]}" "$requires" "${plugins[@]}"; do
  name=$(basename "$f")
  # minisign reads the password, if any, on standard input; with none it
  # reads an empty one, which only a key without a password takes.
  if [ -n "${OBEYA_MINISIGN_PASSWORD:-}" ]; then printf '%s\n' "$OBEYA_MINISIGN_PASSWORD"; fi |
    minisign -S -s "$secret" -m "$f" -t "tehas-obeya $tag $name" >/dev/null
  minisign -V -p "$public" -m "$f" | grep -qx "Trusted comment: tehas-obeya $tag $name" ||
    { echo "$name: the signature does not hold with $public" >&2; exit 1; }
  echo "signed $name"
done
