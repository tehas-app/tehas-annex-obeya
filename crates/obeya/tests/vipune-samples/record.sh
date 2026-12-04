#!/bin/sh
# Records Obeya's talks with a real vipune (`vipune mcp`) into a new
# folder, for tests/it/vipune_samples.rs. Usage:
#   record.sh <vipune> <models> <directory>
# <vipune> is the vipune program (0.20.3: `cargo install vipune --version
# 0.20.3 --locked`), <models> a model cache holding the model it pins, as
# the Hugging Face hub lays it out (fill it once with network:
# `HOME=$(mktemp -d) HF_HOME=<models> vipune search hello`; its
# refs/<revision> holds the commit with no newline), and
# <directory> a new or empty folder outside the repository. The samples
# land in <directory>/samples with a MANIFEST; compare them with this
# folder's and copy them in by hand. Nothing in the repository is written.
#
# The repository's own test record_the_vipune_samples runs Obeya's memory
# against a stand-in that passes every start on to <vipune> and keeps its
# arguments, what Obeya sent and what vipune printed. 05-conflict is
# asked here, by hand: the line of 03 again, without force, in the store
# 03 wrote, so the conflict answer is kept as vipune gives it.
set -eu

real=${1:?usage: record.sh <vipune> <models> <directory>}
models=${2:?usage: record.sh <vipune> <models> <directory>}
out=${3:?usage: record.sh <vipune> <models> <directory>}
here=$(cd "$(dirname "$0")" && pwd)
repo=$(git -C "$here" rev-parse --show-toplevel)
real=$(cd "$(dirname "$real")" && pwd)/$(basename "$real")
models=$(cd "$models" && pwd)

mkdir -p "$out"
test -z "$(ls -A "$out")" || { echo "$out is not empty" >&2; exit 1; }
out=$(cd "$out" && pwd)
mkdir "$out/samples" "$out/home"
ln -s "$models" "$out/models"

# The recording stand-in: the start's name comes from the test, through
# the file next.
cat > "$out/vipune" <<STAND
#!/bin/sh
name=\$(cat '$out/next')
printf '%s\n' "\$*" > '$out/samples/'"\$name.args"
tee '$out/samples/'"\$name.in.jsonl" | '$real' "\$@" | tee '$out/samples/'"\$name.out.jsonl"
STAND
chmod 755 "$out/vipune"

(cd "$repo" && OBEYA_VIPUNE_RECORD="$out" cargo test --locked -p obeya --test it -- \
    --ignored --exact vipune_samples::record_the_vipune_samples)

# 05-conflict: 03's messages with force off, sent to vipune in the shared
# store as Obeya starts it. Input stays open until vipune has answered.
s="$out/samples"
sed 's/"force":true/"force":false/' "$s/03-store-close.in.jsonl" > "$s/05-conflict.in.jsonl"
cp "$s/03-store-close.args" "$s/05-conflict.args"
root="$out/home/vipune"
(cd "$root" && { cat "$s/05-conflict.in.jsonl"; sleep 10; } |
    env -i PATH=/usr/bin:/bin HOME="$root" XDG_DATA_HOME="$root/data" \
        XDG_CONFIG_HOME="$root/config" XDG_CACHE_HOME="$root/cache" \
        HF_HOME="$models" HF_HUB_OFFLINE=1 \
        "$real" --project obeya mcp > "$s/05-conflict.out.jsonl")

version=$("$real" --json version | sed -n 's/.*"version": *"\([^"]*\)".*/\1/p')
repo_dir=$(ls -d "$models"/hub/models--*)
model=$(basename "$repo_dir" | sed 's/^models--//; s/--/\//')
revision=$(ls "$repo_dir/refs")
{
    echo "# vipune's answers to Obeya over \`vipune mcp\`, recorded by record.sh"
    echo "# on $(date -u +%F). Record with record.sh only; do not edit."
    echo "vipune $version"
    echo "model $model"
    echo "revision $revision"
    (cd "$s" && sha256sum -- *.args *.jsonl)
} > "$s/MANIFEST"
echo "recorded in $s"
