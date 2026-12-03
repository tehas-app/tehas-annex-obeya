#!/usr/bin/env bash
# shellcheck shell=bash
# The detached gate of this repository, #479. bash, not sh: the version
# step sources scripts/release-version.sh, which is bash by its own header.
#
# There is no scripts/verify.sh here: this mirrors the gate job of
# .github/workflows/check.yml (format, lints, tests, the release's build
# line) plus scripts/architecture.py --force --base <base>, so a detached
# run carries what CI will run and the log tells the whole story: every
# step echoes the call it runs before running it, carries its own EXIT_
# line, and the final exit codes line lists every step, the release's
# build line steps included.
#
# Usage: scripts/gate.sh [log-path] [base-ref]
#   log-path  where to write; default /mnt/bulk/work/wt/<branch>-gate-<head>.log
#   base-ref  the base architecture.py compares with; default origin/v1.1
# The environment is the caller's: set CARGO_TARGET_DIR, HOME and TMPDIR
# as your lane names them before calling. Run detached: the caller owns
# the setsid, this script only writes the log.
set -u

ROOT=$(git rev-parse --show-toplevel) || exit 2
cd "$ROOT" || exit 2
HEAD=$(git rev-parse HEAD)
BRANCH=$(git rev-parse --abbrev-ref HEAD)
LOG=${1:-/mnt/bulk/work/wt/$BRANCH-gate-$HEAD.log}
BASE=${2:-origin/v1.1}
CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$ROOT/target}
export CARGO_TARGET_DIR

{
echo "head=$HEAD $(date -u +%FT%TZ)"
echo "no scripts/verify.sh in this repo: mirror of check.yml gate job (fmt, lints, tests, release build line) plus architecture.py --force --base $BASE"
echo "branch=$BRANCH base=$BASE"
echo "start=$(date -u +%FT%TZ)"
declare EXIT_fmt EXIT_clippy EXIT_tests EXIT_build EXIT_arch

run() {
    # name, then the call: the log shows what ran, not only what it cost.
    NAME=$1
    shift
    echo "== $NAME: $*"
    "$@"
    CODE=$?
    echo "EXIT_$NAME=$CODE"
    # printf -v assigns the same variable a name at run time, without the
    # eval that makes shellcheck read every EXIT_ name as never assigned.
    printf -v "EXIT_$NAME" '%s' "$CODE"
}

run fmt cargo fmt --all --check
run clippy cargo clippy --locked --workspace --all-targets -- -D warnings
run tests cargo test --locked
run build cargo build --locked -p obeya --bin tehas-obeya

echo "== usage: tehas-obeya --help answers with usage and exit code 64"
usage=$("$CARGO_TARGET_DIR/debug/tehas-obeya" --help 2>&1) && rc=0 || rc=$?
if [ "$rc" -eq 64 ] && echo "$usage" | grep -q '^usage: tehas-obeya serve'; then
    CODE=0
else
    echo "the built program does not start: $usage" >&2
    CODE=1
fi
echo "EXIT_usage=$CODE"
EXIT_usage=$CODE

echo "== fixtureflag: the usage names --fixture"
if echo "$usage" | grep -qE '^ *(usage: )?tehas-obeya serve .*--fixture'; then
    CODE=0
else
    echo "the usage does not name --fixture: $usage" >&2
    CODE=1
fi
echo "EXIT_fixtureflag=$CODE"
EXIT_fixtureflag=$CODE

echo "== version: release-version.sh takes crates/obeya's version in release form"
. scripts/release-version.sh
version=$(crate_version)
if release_version "$version"; then
    CODE=0
else
    echo "crates/obeya's version is not X.Y.Z, X.Y.Z-alpha.N, X.Y.Z-beta.N or X.Y.Z-rc.N: $version" >&2
    CODE=1
fi
echo "EXIT_version=$CODE"
EXIT_version=$CODE

run arch python3 -I scripts/architecture.py --force --base "$BASE"

echo "exit codes: fmt=$EXIT_fmt clippy=$EXIT_clippy tests=$EXIT_tests build=$EXIT_build usage=$EXIT_usage fixtureflag=$EXIT_fixtureflag version=$EXIT_version arch=$EXIT_arch"
echo "DONE $(date -u +%FT%TZ)"
} >> "$LOG" 2>&1
