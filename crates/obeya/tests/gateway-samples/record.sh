#!/bin/sh
# Records the gateway samples again on the commit the MANIFEST names, and
# compares them with it. Usage: record.sh <directory>, a new or empty one
# outside the repository's samples; nothing in the repository is written.
#
# The commit is unpacked into <directory>/obeya. tests/it/gateway_samples.rs
# is put in from the checked-out branch with what that commit needs: the
# crates' paths as that commit's one crate wrote them (obeya_store was
# obeya's store module, obeya_core::digest's hex and sha256 were obeya's
# own, and obeya_core's and obeya_port's modules obeya's), the chat's
# kind as a word ("wizard", "ticket", "epic") where the branch has
# ChatKind, a tool set written as JSON where the branch writes the port's
# ToolSpec through the gateway, and common::signed_in_industry, the fake
# industry's start that came later, written out. The samples land in
# <directory>/samples.
#
# One change to that commit's own code: the list_tickets tool's stage
# filter offers the word idea first, the Idea stage that came after it
# (D22). The owner added it to the tool set on 2026-11-22; it is the one
# change to the tool set since v0.6.3.
#
# The samples are the oracle, so a difference is reported and not copied
# in. The build goes to a directory of its own under CARGO_TARGET_DIR, or
# under <directory>: cargo tells the two trees' builds of obeya apart by
# the files' times only, so sharing one would build the branch's code.
set -eu

out=${1:?usage: record.sh <directory>}
here=$(cd "$(dirname "$0")" && pwd)
repo=$(git -C "$here" rev-parse --show-toplevel)
commit=$(sed -n 's/^obeya \([0-9a-f]\{40\}\)$/\1/p' "$here/MANIFEST")
test -n "$commit" || { echo "MANIFEST names no commit" >&2; exit 1; }

mkdir -p "$out"
test -z "$(ls -A "$out")" || { echo "$out is not empty" >&2; exit 1; }
out=$(cd "$out" && pwd)
mkdir "$out/obeya" "$out/samples"
git -C "$repo" archive "$commit" | tar -x -C "$out/obeya"

tools="$out/obeya/crates/obeya/src/tools.rs"
sed -i 's/"enum": \["queue", "plan", "build", "review", "stop", "ship"\]/"enum": ["idea", "queue", "plan", "build", "review", "stop", "ship"]/' "$tools"
test "$(grep -c '"enum": \["idea", "queue", "plan", "build", "review", "stop", "ship"\]' "$tools")" -eq 1 ||
    { echo "the stage filter is not the one change" >&2; exit 1; }

it="$out/obeya/crates/obeya/tests/it"
sed -e 's/obeya_store::/obeya::store::/g' -e 's/obeya_core::digest::/obeya::/g' -e 's/obeya_core::/obeya::/g' -e 's/obeya_port::/obeya::/g' \
    -e 's/use obeya::store::{ChatKind, SqliteStore};/use obeya::store::Stores;/' -e 's/SqliteStore::open(\(.*\), obeya::clock::now_ms)/Stores::open(\1)/' -e 's/SqliteStore::open/Stores::open/' \
    -e 's/\[ChatKind::Wizard, ChatKind::Ticket, ChatKind::Epic\]/["wizard", "ticket", "epic"]/' \
    "$repo/crates/obeya/tests/it/gateway_samples.rs" >"$it/gateway_samples.rs"
! grep -n 'obeya_core\|obeya_store' "$it/gateway_samples.rs" || { echo "obeya_core or obeya_store is still named" >&2; exit 1; }
! grep -n 'obeya_port' "$it/gateway_samples.rs" || { echo "obeya_port is still named" >&2; exit 1; }
! grep -n 'ChatKind' "$it/gateway_samples.rs" || { echo "ChatKind is still named" >&2; exit 1; }
# The tool sets as v0.6.3 hands them out, JSON, in place of the port's.
awk '/^\/\/\/ A tool set as the gateway is sent it/ { skip = 1;
         print "fn sent(tools: Vec<Value>) -> String {\n    json!(tools).to_string()\n}"; next }
     skip && /^}$/ { skip = 0; next }
     !skip' "$it/gateway_samples.rs" >"$it/gateway_samples.rs.new"
mv "$it/gateway_samples.rs.new" "$it/gateway_samples.rs"
grep -q '^fn sent(tools: Vec<Value>) -> String {$' "$it/gateway_samples.rs"
! grep -n 'ToolSpec' "$it/gateway_samples.rs" || { echo "ToolSpec is still named" >&2; exit 1; }
sed -i 's/^mod frozen;$/mod frozen;\nmod gateway_samples;/' "$it/main.rs"
grep -qx 'mod gateway_samples;' "$it/main.rs"
# The branch's own, unchanged: it sets only what v0.6.3's World set.
awk '/^\/\/\/ Industry as every test starts it/,/^}$/' \
    "$repo/crates/obeya/tests/it/common.rs" >>"$it/common.rs"
grep -q '^pub fn signed_in_industry' "$it/common.rs"

target="${CARGO_TARGET_DIR:-$out/target}/gateway-samples-$commit"
(cd "$out/obeya" && OBEYA_RECORD_GATEWAY_SAMPLES="$out/samples" \
    CARGO_TARGET_DIR="$target" cargo test -p obeya --test it gateway_samples:: -- --test-threads 1 --skip the_manifest_names)

# The MANIFEST's lines are "sum  name"; sha256sum reads them as they are.
grep -v -e '^#' -e '^obeya ' "$here/MANIFEST" >"$out/sums"
(cd "$out/samples" && sha256sum -c "$out/sums")
test "$(ls "$out/samples" | wc -l)" -eq "$(wc -l <"$out/sums")" ||
    { echo "a sample was recorded that the MANIFEST does not name" >&2; exit 1; }
echo "the samples recorded on $commit equal the MANIFEST"
