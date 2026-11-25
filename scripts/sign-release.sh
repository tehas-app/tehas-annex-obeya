#!/usr/bin/env bash
# Sign each tarball of a release with Obeya's key, and check each signature
# with the public half before anything is published.
#
#   scripts/sign-release.sh TAG DIST SECRET_KEY_FILE PUBLIC_KEY_FILE
#
# Each signature's trusted comment is "tehas-obeya <tag> <file>", which
# tehas-industry's `industry obeya create` checks, so a signed file of
# another tag or of another product is refused. If the secret key has a
# password, it is read from OBEYA_MINISIGN_PASSWORD in the environment, never
# from an argument; without it the key must have none (minisign -G -W).
# Needs minisign on PATH.
#
# Exit: 0 signed, 64 a bad argument, 1 a failure.
set -euo pipefail

[ $# -eq 4 ] || { sed -n '2,12p' "$0" >&2; exit 64; }
tag=$1 dist=$2 secret=$3 public=$4
[[ $tag =~ ^v[0-9]+\.[0-9]+\.[0-9]+(-(alpha|beta)\.[0-9]+)?$ ]] || { echo "not a release tag: $tag" >&2; exit 64; }
[ -s "$secret" ] || { echo "no secret key in $secret" >&2; exit 1; }
[ -s "$public" ] || { echo "no public key in $public" >&2; exit 1; }
shopt -s nullglob
tarballs=("$dist"/tehas-obeya-"$tag"-linux-*.tar.gz)
[ ${#tarballs[@]} -gt 0 ] || { echo "no tarball of $tag in $dist" >&2; exit 1; }
for f in "${tarballs[@]}"; do
  name=$(basename "$f")
  if [ -n "${OBEYA_MINISIGN_PASSWORD:-}" ]; then
    printf '%s\n' "$OBEYA_MINISIGN_PASSWORD" | minisign -S -s "$secret" -m "$f" -t "tehas-obeya $tag $name" >/dev/null
  else
    minisign -S -s "$secret" -m "$f" -t "tehas-obeya $tag $name" </dev/null >/dev/null
  fi
  minisign -V -p "$public" -m "$f" | grep -qx "Trusted comment: tehas-obeya $tag $name" ||
    { echo "$name: the signature does not hold with $public" >&2; exit 1; }
  echo "signed $name"
done
