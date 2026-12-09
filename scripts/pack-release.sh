#!/usr/bin/env bash
# Pack one architecture of a release: the program alone at the top of a
# tarball, and its sha256 file, named as tehas-industry's `industry annex
# apply obeya` reads them. The x86_64 pack also writes the release's one
# requires file, the program's own `requires --json`.
#
#   scripts/pack-release.sh TAG DIST ARCH PROGRAM
#
# TAG is vX.Y.Z, DIST the directory the assets go to, ARCH x86_64 or
# aarch64, PROGRAM the built tehas-obeya. The tarball is
# tehas-obeya-TAG-linux-ARCH.tar.gz and holds one file, tehas-obeya, which
# industry unpacks by that name. The release carries the program alone:
# what it answers with is inside it. The x86_64 pack, the architecture the
# release runs on, runs PROGRAM requires --json and writes its answer as
# tehas-obeya-TAG-requires.json: the industry API versions this Obeya needs
# and serves. A program that fails, says nothing, or says anything but one
# line starting {"requires":1, stops the pack. The x86_64 pack also packs
# the room plugin, plugin/room beside this script's folder, as
# tehas-obeya-TAG-plugin.tgz: its tehas-plugin.json, with requires.obeya
# set to the tag's <major>.<minor>, and its built dist/, with no
# node_modules, prototype or tests, packed from one list of its files. A
# manifest that claims another requires.obeya, or names a dist/ file that
# is not on that list, stops the pack, and so does a link anywhere under
# dist/ (dist/ itself among them) or anything there but a regular file or
# a folder, a dot file or folder in what the asset carries, or a path the
# manifest gives (a view's entry, a skill, a module's source) that is not
# under dist/; a tree without plugin/room packs the program alone and
# says the plugin was left out. A plugin asset of TAG already in DIST, and
# its signature, are removed first. The signatures are the release
# workflow's.
#
# Exit: 0 packed, 64 a bad argument, 1 a failure.
set -euo pipefail

[ $# -eq 4 ] || { sed -n '2,32p' "$0" >&2; exit 64; }
tag=$1 dist=$2 arch=$3 program=$4
# shellcheck source=scripts/release-version.sh
. "$(dirname "$(readlink -f "$0")")/release-version.sh"
release_tag "$tag" || { echo "not a release tag: $tag" >&2; exit 64; }
case $arch in x86_64 | aarch64) ;; *) echo "not an architecture: $arch" >&2; exit 64 ;; esac
[ -f "$program" ] || { echo "no program at $program" >&2; exit 1; }

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
if [ "$arch" = x86_64 ]; then
  "$program" requires --json >"$stage/requires.json" ||
    { echo "$program requires --json failed" >&2; exit 1; }
  [ -s "$stage/requires.json" ] || { echo "$program requires --json said nothing" >&2; exit 1; }
  # One line with its newline: one newline in all, and it is the last byte.
  first=$(head -n 1 "$stage/requires.json")
  [ "$(wc -l <"$stage/requires.json")" -eq 1 ] && [ -z "$(tail -c 1 "$stage/requires.json")" ] &&
    [[ $first == '{"requires":1,'* ]] ||
    { echo "$program requires --json is not one line starting {\"requires\":1,: $first" >&2; exit 1; }
fi
# The room plugin, beside the program: a tree without plugin/room packs
# the program as before and says the plugin was left out. A plugin asset
# of this tag already in DIST, and its signature, from an earlier run, go
# first, so a pack that writes none leaves none to be signed.
if [ "$arch" = x86_64 ]; then
  rm -f "$dist/tehas-obeya-$tag-plugin.tgz" "$dist/tehas-obeya-$tag-plugin.tgz.minisig"
fi
plugin=$(dirname "$(dirname "$(readlink -f "$0")")")/plugin/room
if [ "$arch" = x86_64 ] && [ ! -e "$plugin" ]; then
  echo "no plugin/room in this tree: the plugin was left out" >&2
elif [ "$arch" = x86_64 ]; then
  mkdir "$stage/plugin"
  # The manifest and dist/ are read before anything is written. The
  # asset's file list is made once, from dist/ less any node_modules,
  # prototype or tests in it, and every dist/ path the manifest names must
  # be a file on that list; the list is what is copied and packed, so the
  # asset holds exactly what was checked. The manifest's copy in the asset claims the annex it belongs
  # to, requires.obeya, as the tag's <major>.<minor> (2.0 for v2.0.0-rc.2),
  # the form the plugin manifest schema and industry's host take; a source
  # that already claims another value, a three part one or a prerelease
  # tail among them, stops the pack.
  annex=${tag#v}
  annex=${annex%%-*}
  annex=${annex%.*}
  python3 -I - "$plugin/tehas-plugin.json" "$stage/plugin" "$annex" "$tag" <<'PY' || exit 1
import json, os, shutil, stat, sys

src, out, annex, tag = sys.argv[1:]
root = os.path.dirname(src)
# The folders a checkout may hold inside dist/ that the asset never carries.
LEFT_OUT = {"node_modules", "prototype", "tests"}
try:
    with open(src, encoding="utf-8") as f:
        manifest = json.load(f)
except (OSError, ValueError) as e:
    sys.exit(f"plugin/room/tehas-plugin.json cannot be read as JSON: {e}")
if not isinstance(manifest, dict):
    sys.exit("plugin/room/tehas-plugin.json is not a JSON object.")


def named(value):
    if isinstance(value, dict):
        for v in value.values():
            yield from named(v)
    elif isinstance(value, list):
        for v in value:
            yield from named(v)
    elif isinstance(value, str) and value.startswith("dist/"):
        yield value


if os.path.islink(os.path.join(root, "dist")):
    sys.exit("plugin/room/dist is a link, and the plugin asset holds regular files and folders alone.")
if not os.path.isdir(os.path.join(root, "dist")):
    sys.exit("plugin/room/dist is not built.")
# The asset's list: dist/ and the folders and files under it, less the
# left out names, each path relative to plugin/room. Nothing under dist/,
# left out or not, may be a link or anything but a regular file or a
# folder: os.walk does not follow links, and lstat sees each one. A dot
# file or folder on the list is refused rather than left out.
folders, files = ["dist"], []
for top, subs, names in os.walk(os.path.join(root, "dist")):
    rel = os.path.relpath(top, root)
    kept = not LEFT_OUT & set(rel.split("/"))
    for name in sorted(subs + names):
        mode = os.lstat(os.path.join(top, name)).st_mode
        if stat.S_ISLNK(mode):
            sys.exit(f"plugin/room/{rel}/{name} is a link, and the plugin asset holds regular files and folders alone.")
        if not (stat.S_ISREG(mode) or stat.S_ISDIR(mode)):
            sys.exit(f"plugin/room/{rel}/{name} is not a regular file or a folder, and the plugin asset holds those alone.")
        if kept and name not in LEFT_OUT and name.startswith("."):
            sys.exit(f"plugin/room/{rel}/{name} is a dot file or folder, which the plugin asset never carries.")
        if kept and name not in LEFT_OUT:
            (folders if stat.S_ISDIR(mode) else files).append(f"{rel}/{name}")
    subs.sort()
def paths(manifest):
    """The values the plugin manifest schema gives as paths, wherever they point."""
    def items(value):
        return value if isinstance(value, list) else []

    def entries(value):
        return value.values() if isinstance(value, dict) else []

    yield manifest.get("driver")
    adapter = manifest.get("adapter")
    if isinstance(adapter, dict):
        yield adapter.get("component")
    for key in ("views", "hooks"):
        yield from (v.get("entry") for v in items(manifest.get(key)) if isinstance(v, dict))
    yield from items(manifest.get("skills"))
    for key in ("wasm", "view_wasm"):
        for module in entries(manifest.get(key)):
            if isinstance(module, dict):
                yield module.get("path")
                yield module.get("source")


# Every path value is under dist/, as the asset carries dist/ alone, with
# no climbing, empty or dot part and no leading slash.
for path in paths(manifest):
    if path is None:
        continue
    parts = path.split("/") if isinstance(path, str) else []
    if len(parts) < 2 or parts[0] != "dist" or any(p in ("", ".", "..") for p in parts):
        sys.exit(f"plugin/room/tehas-plugin.json gives the path {json.dumps(path)}, which is not under dist/, and the plugin asset carries dist/ alone.")
for path in named(manifest):
    if path not in files:
        sys.exit(f"plugin/room/tehas-plugin.json names {path}, which is not a built file the plugin asset carries.")
requires = manifest.setdefault("requires", {})
if not isinstance(requires, dict):
    sys.exit("plugin/room/tehas-plugin.json has a requires that is not an object.")
claimed = requires.get("obeya", annex)
if claimed != annex:
    sys.exit(f"plugin/room/tehas-plugin.json claims requires.obeya {json.dumps(claimed)}, not \"{annex}\", the <major>.<minor> of {tag}.")
requires["obeya"] = annex
with open(os.path.join(out, "tehas-plugin.json"), "w", encoding="utf-8") as f:
    json.dump(manifest, f, indent=2, ensure_ascii=False)
    f.write("\n")
for path in folders:
    os.mkdir(os.path.join(out, path))
for path in files:
    shutil.copyfile(os.path.join(root, path), os.path.join(out, path))
    shutil.copymode(os.path.join(root, path), os.path.join(out, path))
# The list tar packs, NUL separated, beside the staged plugin.
with open(out + ".list", "wb") as f:
    for path in ["tehas-plugin.json", *folders, *files]:
        f.write(path.encode() + b"\0")
PY
fi
install -m 0755 "$program" "$stage/tehas-obeya"
mkdir -p "$dist"
name=tehas-obeya-$tag-linux-$arch.tar.gz
# Owned by root and not writable by others whatever the checkout's umask,
# as it lands on the host.
tar --owner=0 --group=0 --numeric-owner --mode='u+rwX,go+rX,go-w' --sort=name \
  -czf "$dist/$name" -C "$stage" tehas-obeya
(cd "$dist" && sha256sum "$name" >"$name.sha256")
echo "$dist/$name"
if [ "$arch" = x86_64 ]; then
  requires=tehas-obeya-$tag-requires.json
  install -m 0644 "$stage/requires.json" "$dist/$requires"
  echo "$dist/$requires"
fi
if [ -d "$stage/plugin" ]; then
  asset=tehas-obeya-$tag-plugin.tgz
  tar --owner=0 --group=0 --numeric-owner --mode='u+rwX,go+rX,go-w' --sort=name \
    --no-recursion -czf "$dist/$asset" -C "$stage/plugin" --null -T "$stage/plugin.list"
  echo "$dist/$asset"
fi
