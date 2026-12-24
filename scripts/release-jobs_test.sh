#!/usr/bin/env bash
# The release workflow's two jobs, run by pack-release_test.sh: what each
# may hold and run, and the text of the steps that take the build's files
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
    /^  [a-z]+:$/ { on = $0 == name }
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

# The build holds nothing but the right to read.
may=$(sed -n '/^    permissions:$/,/^    [a-z]*:$/p' <<<"$build" | grep '^      ' || true)
[ "$may" = "      contents: read" ] || fail "the job build may do more than read: $may"
! grep -qE 'secrets[.[]|environment:' <<<"$build" || fail "the job build names a secret or an environment"
outputs=$(sed -n '/^    outputs:$/,/^    [a-z]*:$/p' <<<"$build" | sed -n 's/^      \([a-z0-9_]*\): .*/\1/p' | paste -sd' ')
[ "$outputs" = "x86_64 aarch64 requires" ] || fail "the job build hands on $outputs, not the three sums"

# The secrets are named by the job that signs, and by no other.
[ "$(grep -v '^ *#' "$workflow" | grep -c 'secrets[.[]')" -eq "$(grep -c 'secrets[.[]' <<<"$release")" ] ||
  fail "a job beside release names a secret"
# That job waits for the build by name, builds nothing, and runs of this
# repository the signing script and the version forms alone.
grep -qx "      needs.build.result == 'success' }}" <<<"$release" || fail "the job release does not ask whether the build passed"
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
[ "$(grep -v '^ *#' "$workflow" | grep -c 'upload-artifact')" -eq 1 ] || fail "more than one step uploads files"
uploaded=$(sed -n '/^          path: |$/,/^      - /p' <<<"$build" | grep -c '^            ' || true)
[ "$uploaded" -eq 3 ] || fail "the job build uploads $uploaded paths, not three"

take=$(step release "the files are the ones the build made")
sign=$(step release "sign, and check each signature with the public key")
[ -n "$take" ] && [ -n "$sign" ] || fail "release.yml's steps that take and sign the files are not there under their names"

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tag=v0.0.1
names=("tehas-obeya-$tag-linux-x86_64.tar.gz" "tehas-obeya-$tag-linux-aarch64.tar.gz" "tehas-obeya-$tag-requires.json")

# fresh: a runner's folder with the three files a build made, and their sums.
fresh() {
  local name
  rm -rf "$tmp/run"
  mkdir -p "$tmp/run/built"
  for name in "${names[@]}"; do echo "$name" >"$tmp/run/built/$name"; done
  X86_64=$(sum "${names[0]}") AARCH64=$(sum "${names[1]}") REQUIRES=$(sum "${names[2]}")
}
sum() { sha256sum <"$tmp/run/built/$1" | cut -d' ' -f1; }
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
