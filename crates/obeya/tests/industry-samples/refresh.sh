#!/usr/bin/env bash
# Copies industry's samples of what it hands Obeya into this directory,
# and the record of each version of each API industry serves
# (api/versions/<api>/<version>.txt) into api-versions/, and writes
# MANIFEST: the industry commit they come from and each file's SHA-256.
# Obeya's tests (tests/it/industry_samples.rs) parse every one.
#
#   refresh.sh <tehas-industry checkout>
#   refresh.sh --at <tehas-industry commit>
#
# The first form copies from a checkout as it stands; its samples must be
# committed. The second fetches the tehas-industry repository at
# /mnt/bulk/work/tehas-industry (or at $TEHAS_INDUSTRY), adds a detached
# worktree at that commit in a temporary directory beside this checkout,
# copies from it and removes the worktree again, also when the copy fails.
# The worktree sits beside the checkout rather than under /tmp, which may be
# small or cleared.
#
# The checkout's samples are made by its own tests
# (crates/workshop/tests/samples/obeya/README.md says how). Exit: 0 copied,
# 1 failed, 64 bad argument.
set -euo pipefail

usage() {
  echo "usage: refresh.sh <tehas-industry checkout>" >&2
  echo "       refresh.sh --at <tehas-industry commit>" >&2
  exit 64
}

here=$(cd "$(dirname "$0")" && pwd)

# Copies the samples from the checkout $1 and writes MANIFEST.
copy_from() {
  local from="$1/crates/workshop/tests/samples/obeya" commit
  if [ ! -d "$from" ]; then
    echo "refresh.sh: $from is not there" >&2
    exit 1
  fi
  commit=$(git -C "$1" rev-parse HEAD)
  if [ ! -d "$1/api/versions" ]; then
    echo "refresh.sh: $1/api/versions is not there" >&2
    exit 1
  fi
  if [ -n "$(git -C "$1" status --porcelain -- crates/workshop/tests/samples/obeya api/versions)" ]; then
    echo "refresh.sh: the samples or the API records in $1 are not committed" >&2
    exit 1
  fi

  find "$here" -maxdepth 1 -type f \( -name '*.json' -o -name '*.sse' \) -delete
  rm -rf "$here/api-versions"
  cp "$from"/*.json "$from"/*.sse "$here"/
  local record api
  for record in "$1"/api/versions/*/*.txt; do
    api=$(basename "$(dirname "$record")")
    mkdir -p "$here/api-versions/$api"
    cp "$record" "$here/api-versions/$api/"
  done
  {
    echo "# What industry hands Obeya, copied by refresh.sh. Do not edit."
    echo "industry $commit"
    (cd "$here" && sha256sum -- *.json *.sse api-versions/*/*.txt)
  } >"$here/MANIFEST"
  echo "refresh.sh: $(ls "$here"/*.json "$here"/*.sse | wc -l) samples and" \
    "$(find "$here/api-versions" -type f -name '*.txt' | wc -l) API records from $commit"
}

if [ $# -eq 2 ] && [ "$1" = "--at" ] && [ -n "$2" ]; then
  industry="${TEHAS_INDUSTRY:-/mnt/bulk/work/tehas-industry}"
  if ! git -C "$industry" rev-parse --git-dir >/dev/null 2>&1; then
    echo "refresh.sh: $industry is not a tehas-industry repository" >&2
    exit 1
  fi
  git -C "$industry" fetch -q
  if ! commit=$(git -C "$industry" rev-parse -q --verify "$2^{commit}"); then
    echo "refresh.sh: $2 is not a commit in $industry" >&2
    exit 1
  fi
  top=$(git -C "$here" rev-parse --show-toplevel)
  tmp=$(mktemp -d "$(dirname "$top")/.refresh-industry.XXXXXX")
  cleanup() {
    git -C "$industry" worktree remove --force "$tmp/industry" 2>/dev/null || true
    rm -rf "$tmp"
    git -C "$industry" worktree prune
  }
  trap cleanup EXIT
  git -C "$industry" worktree add -q --detach "$tmp/industry" "$commit"
  copy_from "$tmp/industry"
elif [ $# -eq 1 ] && [ "$1" != "--at" ] && [ -d "$1" ]; then
  copy_from "$1"
else
  usage
fi
