#!/usr/bin/env bash
# The release workflow's two jobs, run by pack-release_test.sh: when each
# starts and what it runs, and the text of the steps that take the build's files
# and sign them, tried here with a throwaway key made in a temporary
# directory and removed after.
#
# Exit: 0 all hold, 1 one does not. Without minisign on PATH the signing
# step is not tried, and the last line says so.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
workflow=$root/.github/workflows/release.yml

fail() {
  echo "release-jobs: $1" >&2
  exit 1
}

# job NAME: the job's lines, less its comments.
job() {
  awk -v name="  $1:" '
    /^  [A-Za-z0-9_-]+:$/ { on = $0 == name }
    on && $0 !~ /^ *#/' "$workflow"
}
# step JOB NAME: the text of the step's run block, as its shell reads it.
step() {
  job "$1" | awk -v name="      - name: $2" '
    /^      - / { on = $0 == name; run = 0; next }
    on && /^        run: \|$/ { run = 1; next }
    on && run { sub(/^          /, ""); print }'
}
# uses JOB: the actions the job uses, one a line.
uses() { job "$1" | sed -n 's/^ *\(- \)\{0,1\}uses: \([^ ]*\).*/\2/p'; }

build=$(job build) release=$(job release)
[ -n "$build" ] && [ -n "$release" ] || fail "release.yml has no job build or no job release"

# key KEY: the lines under a job's KEY, read from the job's text.
key() { awk -v key="    $1:" '/^    [a-z]/ { on = index($0, key) == 1; next } on'; }
[ "$(sed -n '/^permissions:$/,/^[a-z]*:$/p' "$workflow" | grep '^ ')" = "  contents: read" ] || fail "the workflow's permissions changed"
[ "$(key permissions <<<"$build")" = "      contents: read" ] || fail "the job build's permissions changed"
[ "$(key permissions <<<"$release")" = "      contents: write" ] || fail "the job release's permissions changed"
grep -qx '    environment: release' <<<"$release" || fail "the job release is not in the environment release"
both=$(grep -hv '^ *#' "$workflow" "$root/.github/workflows/check.yml")
[ "$(grep -c '^ *environment:' <<<"$both")" -eq 1 ] || fail "another job is in an environment"
[ "$(grep -c '^ \+permissions:' <<<"$both")" -eq 2 ] || fail "another job has permissions of its own"
outputs=$(sed -n '/^    outputs:$/,/^    [a-z]*:$/p' <<<"$build" | sed -n 's/^      \([a-z0-9_]*\): .*/\1/p' | paste -sd' ')
[ "$outputs" = "x86_64 aarch64 requires" ] || fail "the job build hands on $outputs, not the three sums"

# The secrets are named by the job that signs, and by no other.
named=$(grep -v '^ *#' "$workflow" | grep -iE '\bsecrets\b' || true)
# The text is GitHub's expression, not the shell's: a here-document keeps it.
want=$(
  cat <<'EOF'
          OBEYA_MINISIGN_SECRET_KEY: ${{ secrets.OBEYA_MINISIGN_SECRET_KEY }}
          OBEYA_MINISIGN_PASSWORD: ${{ secrets.OBEYA_MINISIGN_PASSWORD }}
EOF
)
[ "$named" = "$want" ] && [ "$(grep -iE '\bsecrets\b' <<<"$release")" = "$want" ] ||
  fail "the workflow names secrets beside the two of the job release: $named"
# Each job starts only when the ones before it passed, asked by name. The
# proofs may be skipped where the tag needs none.
before="      \${{ !cancelled() && needs.gate.result == 'success' && needs.kind.result == 'success' &&
      (needs.proofs.result == 'success' ||
      (needs.proofs.result == 'skipped' && needs.kind.outputs.proofs == 'false'))"
[ "$(key if <<<"$build")" = "$before }}" ] || fail "the job build starts on other terms"
[ "$(key if <<<"$release")" = "$before &&
      needs.build.result == 'success' }}" ] || fail "the job release starts on other terms"
grep -qx '    needs: \[gate, kind, proofs, build\]' <<<"$release" || fail "the job release waits for other jobs"
# The job release builds nothing, and runs of this repository the signing
# script and the version forms alone.
! grep -qE '\b(cargo|rustup|npm|npx|node|zig|python3?)\b|GITHUB_PATH|GITHUB_ENV|self-hosted' <<<"$release" ||
  fail "the job release builds something, or hands a step's setting to the next"
ran=$(grep -oE 'scripts/[A-Za-z0-9_.-]+' <<<"$release" | sort -u | paste -sd' ')
[ "$ran" = "scripts/release-version.sh scripts/sign-release.sh" ] || fail "the job release runs $ran"

# Each action of the two jobs is one of these, at a full commit.
listed() {
  local got
  got=$(uses "$1" | sed -E 's/@[0-9a-f]{40}$//' | paste -sd' ')
  [ "$got" = "$2" ] || fail "the job $1 uses $got"
}
listed build "actions/checkout actions/setup-node actions/upload-artifact"
listed release "actions/checkout actions/download-artifact"
[ "$(grep -c 'upload-artifact' <<<"$both")" -eq 1 ] || fail "more than one step uploads files"
want=$(
  cat <<'EOF'
            ${{ runner.temp }}/dist/tehas-obeya-${{ github.ref_name }}-linux-x86_64.tar.gz
            ${{ runner.temp }}/dist/tehas-obeya-${{ github.ref_name }}-linux-aarch64.tar.gz
            ${{ runner.temp }}/dist/tehas-obeya-${{ github.ref_name }}-requires.json
EOF
)
[ "$(sed -n '/^          path: |$/,/^      - /p' <<<"$build" | grep '^            ')" = "$want" ] || fail "the job build uploads other files"

main=$(step build "the tag's commit stands on main")
[ -n "$main" ] && [ "$main" = "$(step release "the tag's commit stands on main")" ] || fail "the two jobs do not both ask whether the tag's commit stands on main"
for half in "$build" "$release"; do
  keys=$(awk '/^      - / { on = $0 == "      - name: the tag\047s commit stands on main"; next } on && /^        [^ ]/' <<<"$half")
  [ "$keys" = "        run: |" ] || fail "the step that asks for main holds more than its run block: $keys"
done
[ "$(grep -cx '          fetch-depth: 0' <<<"$build")" -eq 1 ] && [ "$(grep -cx '          fetch-depth: 0' <<<"$release")" -eq 1 ] ||
  fail "a job's checkout has no history to find main in"
take=$(step release "the files are the ones the build made")
sign=$(step release "sign, and check each signature with the public key")
sums=$(step build "the three sums, for the job that signs")
proofs=$(step release "the tag's proofs passed, or it needs none")
[ -n "$take" ] && [ -n "$sign" ] && [ -n "$sums" ] && [ -n "$proofs" ] || fail "release.yml's steps that take and sign the files are not there under their names"

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tag=v0.0.1
names=("tehas-obeya-$tag-linux-x86_64.tar.gz" "tehas-obeya-$tag-linux-aarch64.tar.gz" "tehas-obeya-$tag-requires.json")

# fresh: a runner's folder with the three files a build made, their sums as
# the job build gives them, and minisign where the job release puts it.
fresh() {
  local name
  rm -rf "$tmp/run"
  mkdir -p "$tmp/run/built" "$tmp/run/minisign-linux/x86_64"
  if command -v minisign >/dev/null; then ln -s "$(command -v minisign)" "$tmp/run/minisign-linux/x86_64/minisign"; fi
  for name in "${names[@]}"; do echo "$name" >"$tmp/run/built/$name"; done
  env -i PATH="$PATH" DIST="$tmp/run/built" TAG="$tag" GITHUB_OUTPUT="$tmp/outputs" \
    bash --noprofile --norc -eo pipefail -c ": >\"\$GITHUB_OUTPUT\"; $sums"
  X86_64=$(output x86_64) AARCH64=$(output aarch64) REQUIRES=$(output requires)
}
output() { sed -n "s/^$1=//p" "$tmp/outputs"; }
# runs TEXT: a step's text, as GitHub's `shell: bash` starts it.
runs() {
  (cd "$root" && env -i PATH="$PATH" HOME="$tmp" RUNNER_TEMP="$tmp/run" TAG="$tag" \
    X86_64="$X86_64" AARCH64="$AARCH64" REQUIRES="$REQUIRES" \
    OBEYA_MINISIGN_SECRET_KEY="${secret:-}" OBEYA_MINISIGN_PASSWORD="${password:-}" OBEYA_MINISIGN_PUBLIC_KEY="${public:-}" \
    bash --noprofile --norc -eo pipefail -c "$1") >"$tmp/said" 2>&1
}
# refused WHAT WORDS: the step that takes the files stops, and says so.
refused() {
  if runs "$take"; then fail "$1 was taken"; fi
  grep -qF -- "$2" "$tmp/said" || fail "$1 was refused with other words: $(cat "$tmp/said")"
}

fresh
runs "$take" || fail "the build's own files were refused: $(cat "$tmp/said")"
[ "$(find "$tmp/run/dist" -mindepth 1 | wc -l)" -eq 5 ] || fail "the files taken are not three and two sums"
(cd "$tmp/run/dist" && sha256sum --check --strict --quiet -- *.sha256) || fail "a written .sha256 does not hold"

fresh; echo more >>"$tmp/run/built/${names[0]}"
refused "a changed file" "is not the file the build made"
fresh; echo old >"$tmp/run/built/${names[2]}"
refused "an older file" "is not the file the build made"
fresh; echo x >"$tmp/run/built/tehas-obeya-v9.9.9-linux-x86_64.tar.gz"
refused "a fourth file" "handed on 4 files"
fresh; echo x >"$tmp/run/built/.hidden"
refused "a hidden file" "handed on 4 files"
fresh; rm "$tmp/run/built/${names[1]}"
refused "a missing file" "handed on 2 files"
fresh; mv "$tmp/run/built/${names[1]}" "$tmp/run/built/tehas-obeya-v9.9.9-linux-aarch64.tar.gz"
refused "a file under another tag's name" "is not among the build's files"
fresh; mv "$tmp/run/built/${names[0]}" "$tmp/run/real"; ln -s ../real "$tmp/run/built/${names[0]}"
refused "a link" "is not among the build's files"
fresh; X86_64=""
refused "an empty sum" "the build gave no sum"
fresh; X86_64="$X86_64"$'\n'"$X86_64"
refused "a sum of two lines" "the build gave no sum"
fresh; X86_64=${X86_64^^}
refused "a sum in capitals" "the build gave no sum"
fresh; swap=$X86_64 X86_64=$AARCH64 AARCH64=$swap
refused "two sums swapped" "is not the file the build made"

# stands BRANCH: the step that asks for main, in a checkout of BRANCH.
g() { git -C "$tmp/origin" -c user.name=t -c user.email=t@example.invalid -c commit.gpgsign=false "$@"; }
git init -q -b main "$tmp/origin"
g commit -q --allow-empty -m one && g branch older && g commit -q --allow-empty -m two
g switch -q -c side && g commit -q --allow-empty -m three && g switch -q main
stands() {
  rm -rf "$tmp/checkout"
  git clone -q -b "$1" "$tmp/origin" "$tmp/checkout"
  [ $# -eq 1 ] || git -C "$tmp/checkout" update-ref -d refs/remotes/origin/main
  (cd "$tmp/checkout" && bash --noprofile --norc -eo pipefail -c "$main") >/dev/null 2>&1
}
stands main || fail "the newest commit of main was refused"
stands older || fail "an older commit of main was refused"
! stands side || fail "a commit beside main was taken"
! stands main without || fail "a checkout that does not know main was taken"

# proved TAG RESULT: the step that asks for the proofs, with their result.
proved() { (cd "$root" && env -i PATH="$PATH" TAG="$1" PROOFS="$2" bash --noprofile --norc -eo pipefail -c "$proofs") >/dev/null 2>&1; }
for t in v1.2.3 v1.2.3-rc.1; do
  proved "$t" success || fail "$t was refused with its proofs"
  ! proved "$t" skipped || fail "$t went on without its proofs"
done
proved v1.2.3-beta.1 skipped || fail "a beta was refused without proofs"

if ! command -v minisign >/dev/null; then
  echo "release-jobs: the jobs hold; minisign is not on PATH, so signing was not tried"
  exit 0
fi
printf 'test-pass\ntest-pass\n' | minisign -G -f -p "$tmp/key.pub" -s "$tmp/key.sec" >/dev/null 2>&1
secret=$(cat "$tmp/key.sec") public=$(cat "$tmp/key.pub") password=test-pass
# taken: the files, taken; what follows changes them before they are signed.
taken() {
  fresh
  runs "$take" || fail "the build's own files were refused: $(cat "$tmp/said")"
}
# unsigned WHAT WORDS: the signing step stops, says so, and signs nothing.
unsigned() {
  if runs "$sign"; then fail "$1 was signed"; fi
  grep -qF -- "$2" "$tmp/said" || fail "$1 was refused with other words: $(cat "$tmp/said")"
  [ -z "$(find "$tmp/run" -name '*.minisig')" ] || fail "$1 left a signature"
}

taken
runs "$sign" || fail "the files were not signed: $(cat "$tmp/said")"
[ "$(find "$tmp/run/dist" -mindepth 1 | wc -l)" -eq 8 ] || fail "the signed release is not eight files"
for name in "${names[@]}"; do
  said=$(minisign -V -p "$tmp/key.pub" -m "$tmp/run/dist/$name")
  grep -qxF "Trusted comment: tehas-obeya $tag $name" <<<"$said" || fail "$name's signature has another comment"
done
[ -z "$(find "$tmp/run" -maxdepth 1 -name 'key.*' -o -maxdepth 1 -name 'pub.*')" ] || fail "the key stayed behind"
! grep -qF -- "$password" "$tmp/said" || fail "the step printed the password"

taken; echo more >>"$tmp/run/dist/${names[0]}"
unsigned "a file changed after it was taken" "computed checksum"
taken; mv "$tmp/run/dist/${names[0]}.sha256" "$tmp/run/dist/tehas-obeya-$tag-linux-riscv64.tar.gz"
unsigned "a file in the place of a .sha256" "holds no ${names[0]}.sha256"
taken; echo x >"$tmp/run/dist/tehas-obeya-$tag-linux-riscv64.tar.gz"
unsigned "a file added after the others were taken" "holds 6 files"
taken; rm "$tmp/run/dist/${names[1]}.sha256"
unsigned "a release without a .sha256" "holds 4 files"
for half in secret password public; do
  taken
  keep=${!half}; printf -v "$half" ''
  unsigned "a release with no $half" "is not set"
  printf -v "$half" '%s' "$keep"
done
taken; password=wrong
if runs "$sign"; then fail "a wrong password signed"; fi
[ -z "$(find "$tmp/run" -maxdepth 1 -name 'key.*')" ] || fail "the key stayed behind after a wrong password"
echo "release-jobs: the two jobs, the files taken and the signatures hold"
