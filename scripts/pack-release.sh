#!/usr/bin/env bash
# Pack one architecture of a release: the program alone at the top of a
# tarball, and its sha256 file, named as tehas-industry's `industry obeya
# create` reads them.
#
#   scripts/pack-release.sh TAG DIST ARCH PROGRAM
#
# TAG is vX.Y.Z, DIST the directory the assets go to, ARCH x86_64 or
# aarch64, PROGRAM the built tehas-obeya. The tarball is
# tehas-obeya-TAG-linux-ARCH.tar.gz and holds one file, tehas-obeya, which
# industry unpacks by that name. The release carries the program alone:
# what it answers with is inside it. The signature is the release workflow's.
#
# Exit: 0 packed, 64 a bad argument, 1 a failure.
set -euo pipefail

[ $# -eq 4 ] || { sed -n '2,14p' "$0" >&2; exit 64; }
tag=$1 dist=$2 arch=$3 program=$4
# shellcheck source=scripts/release-version.sh
. "$(dirname "$(readlink -f "$0")")/release-version.sh"
release_tag "$tag" || { echo "not a release tag: $tag" >&2; exit 64; }
case $arch in x86_64 | aarch64) ;; *) echo "not an architecture: $arch" >&2; exit 64 ;; esac
[ -f "$program" ] || { echo "no program at $program" >&2; exit 1; }

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
install -m 0755 "$program" "$stage/tehas-obeya"
mkdir -p "$dist"
name=tehas-obeya-$tag-linux-$arch.tar.gz
# Owned by root and not writable by others whatever the checkout's umask,
# as it lands on the host.
tar --owner=0 --group=0 --numeric-owner --mode='u+rwX,go+rX,go-w' --sort=name \
  -czf "$dist/$name" -C "$stage" tehas-obeya
(cd "$dist" && sha256sum "$name" >"$name.sha256")
echo "$dist/$name"
