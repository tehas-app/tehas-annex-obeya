#!/bin/sh
# Records the gateway samples again on the commit the MANIFEST names, and
# compares them with it. Usage: record.sh <directory>, a new or empty one
# outside the repository's samples; nothing in the repository is written.
#
# The commit is unpacked into <directory>/obeya.
# tests/it/gateway_samples.rs is put in from the checked-out branch with
# what that commit needs: the crates' paths as that commit's one crate
# wrote them (obeya_store was obeya's store module, obeya_core::digest's
# hex and sha256 were obeya's own, and obeya_core's, obeya_port's and
# obeya_adapters' modules obeya's), the chat's kind as a word ("wizard",
# "ticket", "epic") where the branch has ChatKind, a tool set written as
# JSON where the branch writes the port's ToolSpec through the gateway,
# decide's items by that commit's one decide.rs, and
# common::signed_in_industry, the fake industry's start that came later,
# written out. The branch's fake is set by industry's answer (common::Ask)
# and that commit's by method and path, so the asks the branch's tests
# name are written as that commit's routes, in a shim put after it. The
# samples land in <directory>/samples.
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
sed -e 's/obeya_store::/obeya::store::/g' -e 's/obeya_core::digest::/obeya::/g' -e 's/obeya_core::/obeya::/g' -e 's/obeya_port::/obeya::/g' -e 's/obeya_adapters::/obeya::/g' \
    -e 's/use obeya::store::{ChatKind, SqliteStore};/use obeya::store::Stores;/' -e 's/SqliteStore::open(\(.*\), obeya::clock::now_ms)/Stores::open(\1)/' -e 's/SqliteStore::open/Stores::open/' \
    -e 's/decide::[a-z_]*::\([A-Za-z_]\)/decide::\1/g' \
    -e 's/\[ChatKind::Wizard, ChatKind::Ticket, ChatKind::Epic\]/["wizard", "ticket", "epic"]/' \
    "$repo/crates/obeya/tests/it/gateway_samples.rs" >"$it/gateway_samples.rs"
! grep -n 'obeya_core\|obeya_store' "$it/gateway_samples.rs" || { echo "obeya_core or obeya_store is still named" >&2; exit 1; }
! grep -n 'obeya_port' "$it/gateway_samples.rs" || { echo "obeya_port is still named" >&2; exit 1; }
! grep -n 'obeya_adapters' "$it/gateway_samples.rs" || { echo "obeya_adapters is still named" >&2; exit 1; }
! grep -n 'ChatKind' "$it/gateway_samples.rs" || { echo "ChatKind is still named" >&2; exit 1; }
! grep -n 'decide::[a-z_]*::' "$it/gateway_samples.rs" || { echo "a decide module is still named" >&2; exit 1; }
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
cat >>"$it/common.rs" <<'EOF'

/// The answers the branch's tests set, as that commit's routes.
#[derive(Clone, Copy)]
pub enum Ask {
    Take,
    Me,
    Access,
    Tickets,
    Releases,
    Ticket(u64),
    Skills,
}

impl FakeIndustry {
    /// A yes on factory "acme", or none for the person's own asks.
    pub fn set_ask(&self, ask: Ask, body: Value) {
        self.set_on("acme", ask, body);
    }

    pub fn set_on(&self, f: &str, ask: Ask, body: Value) {
        let (method, path) = match ask {
            Ask::Take => (Method::POST, "/obeya/take".to_owned()),
            Ask::Me => (Method::GET, "/obeya/who".to_owned()),
            Ask::Access => (Method::GET, format!("/obeya/who?factory={f}")),
            Ask::Tickets => (Method::GET, format!("/obeya/f/{f}/tickets")),
            Ask::Releases => (Method::GET, format!("/obeya/f/{f}/releases")),
            Ask::Ticket(n) => (Method::GET, format!("/obeya/f/{f}/ticket/{n}")),
            Ask::Skills => (Method::GET, format!("/obeya/f/{f}/skills")),
        };
        self.set(method, &path, 200, body);
    }
}
EOF
# The branch's set(Ask, ..) is that commit's set(Method, path, status, ..).
for f in "$it/common.rs" "$it/gateway_samples.rs"; do
    sed -z -i 's/\.set(\(\s*\)Ask::/.set_ask(\1Ask::/g' "$f"
    ! grep -z -q '\.set(\s*Ask::' "$f" || { echo "$f still sets the fake by Ask" >&2; exit 1; }
done
grep -q '\.set_ask(' "$it/gateway_samples.rs" || { echo "the branch's tests set no Ask" >&2; exit 1; }

target="${CARGO_TARGET_DIR:-$out/target}/gateway-samples-$commit"
(cd "$out/obeya" && OBEYA_RECORD_GATEWAY_SAMPLES="$out/samples" \
    CARGO_TARGET_DIR="$target" cargo test -p obeya --test it gateway_samples:: -- --test-threads 1 --skip the_manifest_names)

# The MANIFEST's lines are "sum  name"; sha256sum reads them as they are.
grep -v -e '^#' -e '^obeya ' "$here/MANIFEST" >"$out/sums"
(cd "$out/samples" && sha256sum -c "$out/sums")
test "$(ls "$out/samples" | wc -l)" -eq "$(wc -l <"$out/sums")" ||
    { echo "a sample was recorded that the MANIFEST does not name" >&2; exit 1; }
echo "the samples recorded on $commit equal the MANIFEST"
