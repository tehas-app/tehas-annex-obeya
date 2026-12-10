#!/usr/bin/env bash
# shellcheck shell=bash
# The detached gate of this repository. bash, not sh: the version step
# sources scripts/release-version.sh, which is bash by its own header.
#
# There is no scripts/verify.sh here: this mirrors the jobs of
# .github/workflows/check.yml (the rust job: format, lints, tests and the
# release's build line; the pages job: the oracle on the room plugin's
# prototype and on its built view, and the room job: the room plugin's build and tests, when
# node is on the PATH; the architecture job: the two script tests and the
# architecture test; the release job: its checks that need no secrets), so
# a detached run carries what CI will run and the log tells the whole
# story: every step echoes the call it runs before running it, carries
# its own EXIT_ line, and the final exit codes line lists every step.
# The last line is rc=0 only when every step that ran exited 0; a
# skipped step says skipped and stays out of that.
#
# Usage: scripts/gate.sh [log-path] [base-ref]
#   log-path  where to write; default: gate-<branch>-<head>.log in TMPDIR
#   base-ref  the base architecture.py compares with; default origin/main
# The environment is the caller's: set CARGO_TARGET_DIR, HOME and TMPDIR
# as your run names them before calling. Run detached: the caller owns
# the setsid, this script only writes the log.
set -u

ROOT=$(git rev-parse --show-toplevel) || exit 2
cd "$ROOT" || exit 2
HEAD=$(git rev-parse HEAD)
BRANCH=$(git rev-parse --abbrev-ref HEAD)
# A slash in the branch name would ask for a folder that is not there,
# so the default log path keeps the branch as one name, with dashes.
LOG=${1:-${TMPDIR:-/tmp}/gate-${BRANCH//\//-}-$HEAD.log}
BASE=${2:-origin/main}
CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$ROOT/target}
export CARGO_TARGET_DIR

{
echo "head=$HEAD $(date -u +%FT%TZ)"
echo "no scripts/verify.sh in this repo: mirror of check.yml (rust, pages and room when node is present, architecture, release without secrets)"
echo "branch=$BRANCH base=$BASE"
echo "start=$(date -u +%FT%TZ)"
declare EXIT_fmt EXIT_clippy EXIT_tests EXIT_build EXIT_usage EXIT_fixtureflag EXIT_version
declare EXIT_pages EXIT_room EXIT_archtests EXIT_patterns EXIT_arch EXIT_tehas EXIT_vendored EXIT_vendoredagain EXIT_pack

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
run clippy cargo clippy --locked --all-targets -- -D warnings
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
# Sourced, never run, as every release script reads it; shellcheck -x
# follows it from the path the directive names.
# shellcheck source=scripts/release-version.sh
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

if command -v node >/dev/null 2>&1; then
    # The oracle's built target starts the sample program: the fixture
    # relay serves it. The build step above made it at this address.
    export OBEYA_BIN="$CARGO_TARGET_DIR/debug/tehas-obeya"
    # The oracle's enforcement setting decides what a failing run costs,
    # as in check.yml's pages step: one script makes the decision for
    # both files (plugin/room/scripts/oracle-gate.mjs). Enforced, the
    # oracle's own exit code; disabled, a run that printed its totals
    # passes (they are printed once here, with the rest of the run) and
    # a run that printed none never ran and fails. A failed npm ci, the
    # plugin build, or the kit's own hash check (its REFUSED lines) is
    # setup, not the oracle, and fails the gate either way.
    run pages bash -c '
        cd plugin/room || exit 2
        npm ci && npm run build || exit 1
        mode=$(node scripts/oracle-enforcement.mjs) || exit 1
        cd prototype/oracle || exit 2
        npm ci || exit 1
        log=$(mktemp) || exit 2
        ORACLE_KIT_HASHES="$PWD/kit.sha256" npm run test:both > "$log" 2>&1
        rc=$?
        cat "$log"
        node ../../scripts/oracle-gate.mjs "$mode" "$rc" "$log" > /dev/null
        code=$?
        rm -f "$log"
        exit "$code"
    '
    run room bash -c 'cd plugin/room && npm ci && npm run build && npm test'
else
    echo "== pages: node is not on the PATH: the oracle on the room plugin's prototype and built view was skipped"
    echo "EXIT_pages=skipped"
    EXIT_pages=skipped
    echo "== room: node is not on the PATH: the room plugin build and tests were skipped"
    echo "EXIT_room=skipped"
    EXIT_room=skipped
fi

run archtests python3 -I scripts/architecture_test.py
run patterns python3 -I scripts/page_models_pure_test.py
run arch python3 -I scripts/architecture.py --base "$BASE"

run tehas python3 -I scripts/tehas_test.py
echo "== vendored: the tehas files match their MANIFEST, which names a signed release"
if check_vendored "$version" ""; then
    CODE=0
else
    CODE=1
fi
echo "EXIT_vendored=$CODE"
EXIT_vendored=$CODE
echo "== vendored again: the MANIFEST matches the signed tehas release it names"
if check_vendored "$version" "" --again; then
    CODE=0
else
    CODE=1
fi
echo "EXIT_vendoredagain=$CODE"
EXIT_vendoredagain=$CODE
# The pack test signs only when minisign is on the PATH: say which way
# this run goes before it starts, so EXIT_pack says what it covered.
if command -v minisign >/dev/null 2>&1; then
    echo "== minisign: on the PATH: the pack test signs"
else
    echo "== minisign: not on the PATH: the signing half of the pack test is skipped"
fi
# Every script parses, then the pack test runs. The inner bash expands f,
# so its dollar signs are escaped here.
run pack bash -c "for f in scripts/*.sh; do bash -n \"\$f\" || exit 1; done && scripts/pack-release_test.sh"

echo "exit codes: fmt=$EXIT_fmt clippy=$EXIT_clippy tests=$EXIT_tests build=$EXIT_build usage=$EXIT_usage fixtureflag=$EXIT_fixtureflag version=$EXIT_version pages=$EXIT_pages room=$EXIT_room archtests=$EXIT_archtests patterns=$EXIT_patterns arch=$EXIT_arch tehas=$EXIT_tehas vendored=$EXIT_vendored vendoredagain=$EXIT_vendoredagain pack=$EXIT_pack"
# rc is 0 only when every step that ran exited 0. A skipped step is
# neither a pass nor a failure, so it stays out of the computation.
rc=0
for step in fmt clippy tests build usage fixtureflag version pages room \
    archtests patterns arch tehas vendored vendoredagain pack; do
    name="EXIT_$step"
    if [ "${!name}" != skipped ] && [ "${!name}" -ne 0 ]; then
        rc=1
    fi
done
echo "DONE $(date -u +%FT%TZ)"
echo "rc=$rc"
} >> "$LOG" 2>&1
exit $rc
