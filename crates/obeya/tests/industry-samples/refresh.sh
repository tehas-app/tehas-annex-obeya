#!/usr/bin/env bash
# Copies industry's samples of what it hands Obeya into this directory and
# writes MANIFEST: the industry commit they come from and each file's
# SHA-256. Obeya's tests (tests/it/industry_samples.rs) parse every one.
#
#   refresh.sh <tehas-industry checkout>
#
# The checkout's samples are made by its own tests
# (crates/workshop/tests/samples/obeya/README.md says how). Exit: 0 copied,
# 1 failed, 64 bad argument.
set -euo pipefail

if [ $# -ne 1 ] || [ ! -d "$1" ]; then
  echo "usage: refresh.sh <tehas-industry checkout>" >&2
  exit 64
fi
here=$(cd "$(dirname "$0")" && pwd)
from="$1/crates/workshop/tests/samples/obeya"
if [ ! -d "$from" ]; then
  echo "refresh.sh: $from is not there" >&2
  exit 1
fi
commit=$(git -C "$1" rev-parse HEAD)
if [ -n "$(git -C "$1" status --porcelain -- crates/workshop/tests/samples/obeya)" ]; then
  echo "refresh.sh: the samples in $1 are not committed" >&2
  exit 1
fi

find "$here" -maxdepth 1 -type f \( -name '*.json' -o -name '*.sse' \) -delete
cp "$from"/*.json "$from"/*.sse "$here"/
{
  echo "# What industry hands Obeya, copied by refresh.sh. Do not edit."
  echo "industry $commit"
  (cd "$here" && sha256sum -- *.json *.sse)
} >"$here/MANIFEST"
echo "refresh.sh: $(ls "$here"/*.json "$here"/*.sse | wc -l) samples from $commit"
