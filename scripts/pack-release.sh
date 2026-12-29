#!/usr/bin/env bash
# Pack one architecture of a release: the program at the top of a tarball,
# with the room plugin beside it under plugin/room/, and its sha256 file,
# named as tehas-industry's `industry annex apply obeya` reads them. The
# x86_64 pack also writes the release's one requires file, the program's
# own `requires --json`.
#
#   scripts/pack-release.sh TAG DIST ARCH PROGRAM
#
# TAG is vX.Y.Z, DIST the directory the assets go to, ARCH x86_64 or
# aarch64, PROGRAM the built tehas-obeya. The tarball is
# tehas-obeya-TAG-linux-ARCH.tar.gz. It holds the program, tehas-obeya,
# which industry unpacks by that name, and the annex package's one
# embedded plugin, plugin/room/, as the plugin standard (std4, sections 3a
# and 11) and industry's vouch read it: its tehas-plugin.json, its built
# dist/, and its index tehas-package.sha256. The x86_64 pack, the
# architecture the release runs on, runs PROGRAM requires --json and
# writes its answer as tehas-obeya-TAG-requires.json: the industry API
# versions this Obeya needs and serves. A program that fails, says
# nothing, or says anything but one line starting {"requires":1, stops
# the pack.
#
# The plugin comes from plugin/room beside this script's folder: its
# built dist/, with no node_modules, prototype or tests, packed from one
# list of its files. The packed manifest carries the annex claim the
# release workflow writes: requires.annex {"obeya": "<major>.<minor>"} of
# the tag, repo_id from OBEYA_REPO_ID (the repository's immutable id) and
# commit from OBEYA_COMMIT (the 40 hex commit the release is built from),
# both needed in the environment when there is a plugin. The source
# manifest names none of the three, and a requires.obeya there must be the
# tag's <major>.<minor>. The index names every other file of plugin/room/
# with its sha256, one sha256sum line each, sorted by path as bytes. A
# manifest that names a dist/ file not on the list stops the pack, and so
# does a link anywhere under dist/ (dist/ itself among them) or anything
# there but a regular file or a folder, a licence text that is not in
# dist/licences/ (scripts/licences.py writes them), a dot file or folder in what is
# packed, or a path the manifest gives (a view's entry, a skill, a
# module's source) that is not under dist/. A tree without plugin/room
# packs the program alone, and the x86_64 pack says the plugin was left
# out. The signatures are the release workflow's.
#
# Exit: 0 packed, 64 a bad argument, 1 a failure.
set -euo pipefail

[ $# -eq 4 ] || { sed -n '2,42p' "$0" >&2; exit 64; }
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
# The room plugin, beside the program in every architecture's tarball: a
# tree without plugin/room packs the program alone, and the x86_64 pack
# says the plugin was left out.
plugin=$(dirname "$(dirname "$(readlink -f "$0")")")/plugin/room
if [ ! -e "$plugin" ]; then
  [ "$arch" != x86_64 ] || echo "no plugin/room in this tree: the plugin was left out" >&2
else
  # The repository's immutable id and the commit, which industry vouches
  # for as the manifest carries them (std4, section 11).
  repo_id=${OBEYA_REPO_ID:-} commit=${OBEYA_COMMIT:-}
  [ -n "$repo_id" ] && [ "${#repo_id}" -le 64 ] && [[ $repo_id != *[[:cntrl:]]* ]] ||
    { echo "OBEYA_REPO_ID is not one line of 1 to 64 characters, the repository's immutable id the plugin manifest carries" >&2; exit 1; }
  [[ $commit =~ ^[0-9a-f]{40}$ ]] ||
    { echo "OBEYA_COMMIT is not 40 lowercase hex digits, the commit the plugin manifest carries" >&2; exit 1; }
  mkdir -p "$stage/plugin/room"
  # The manifest and dist/ are read before anything is written. The file
  # list is made once, from dist/ less any node_modules, prototype or
  # tests in it, and every dist/ path the manifest names must be a file on
  # that list; the list is what is copied, indexed and packed, so the
  # tarball holds exactly what was checked. The packed manifest claims the
  # annex it belongs to, requires.annex {"obeya": <major>.<minor>} of the
  # tag (2.0 for v2.0.0-rc.3), the form industry's vouch and the plugin
  # manifest schema take.
  annex=${tag#v}
  annex=${annex%%-*}
  annex=${annex%.*}
  python3 -I - "$plugin/tehas-plugin.json" "$stage/plugin/room" "$annex" "$tag" "$repo_id" "$commit" <<'PY' || exit 1
import hashlib, json, os, shutil, stat, sys

src, out, annex, tag, repo_id, commit = sys.argv[1:]
root = os.path.dirname(src)
# The folders a checkout may hold inside dist/ that the package never carries.
LEFT_OUT = {"node_modules", "prototype", "tests"}
INDEX = "tehas-package.sha256"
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
    sys.exit("plugin/room/dist is a link, and the package holds regular files and folders alone.")
if not os.path.isdir(os.path.join(root, "dist")):
    sys.exit("plugin/room/dist is not built.")
# The list: dist/ and the folders and files under it, less the left out
# names, each path relative to plugin/room. Nothing under dist/, left out
# or not, may be a link or anything but a regular file or a folder:
# os.walk does not follow links, and lstat sees each one. A dot file or
# folder on the list is refused rather than left out.
folders, files = ["dist"], []
for top, subs, names in os.walk(os.path.join(root, "dist")):
    rel = os.path.relpath(top, root)
    kept = not LEFT_OUT & set(rel.split("/"))
    for name in sorted(subs + names):
        mode = os.lstat(os.path.join(top, name)).st_mode
        if stat.S_ISLNK(mode):
            sys.exit(f"plugin/room/{rel}/{name} is a link, and the package holds regular files and folders alone.")
        if not (stat.S_ISREG(mode) or stat.S_ISDIR(mode)):
            sys.exit(f"plugin/room/{rel}/{name} is not a regular file or a folder, and the package holds those alone.")
        if kept and name not in LEFT_OUT and name.startswith("."):
            sys.exit(f"plugin/room/{rel}/{name} is a dot file or folder, which the package never carries.")
        if kept and name not in LEFT_OUT:
            (folders if stat.S_ISDIR(mode) else files).append(f"{rel}/{name}")
    subs.sort()
# The licence texts of what the package holds (scripts/licences.py): a package
# without one of them is not made.
for name in ("CRATES.txt", "LIBC.txt", "OBEYA.txt", "RUST.html", "SOLID.txt"):
    if f"dist/licences/{name}" not in files:
        sys.exit(f"plugin/room/dist/licences/{name} is not there: run scripts/licences.py once the room is built.")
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


# Every path value is under dist/, as the package carries dist/ alone, with
# no climbing, empty or dot part and no leading slash.
for path in paths(manifest):
    if path is None:
        continue
    parts = path.split("/") if isinstance(path, str) else []
    if len(parts) < 2 or parts[0] != "dist" or any(p in ("", ".", "..") for p in parts):
        sys.exit(f"plugin/room/tehas-plugin.json gives the path {json.dumps(path)}, which is not under dist/, and the package carries dist/ alone.")
for path in named(manifest):
    if path not in files:
        sys.exit(f"plugin/room/tehas-plugin.json names {path}, which is not a built file the package carries.")
# The claim and the build's two fields are the release's to write: a
# source manifest naming one is refused, as a host refuses one outside an
# annex package (std4, section 4).
for key in ("repo_id", "commit"):
    if key in manifest:
        sys.exit(f"plugin/room/tehas-plugin.json names {key}, which the release writes into the packed manifest alone.")
requires = manifest.setdefault("requires", {})
if not isinstance(requires, dict):
    sys.exit("plugin/room/tehas-plugin.json has a requires that is not an object.")
if "annex" in requires:
    sys.exit("plugin/room/tehas-plugin.json names requires.annex, which the release writes into the packed manifest alone.")
claimed = requires.get("obeya", annex)
if claimed != annex:
    sys.exit(f"plugin/room/tehas-plugin.json claims requires.obeya {json.dumps(claimed)}, not \"{annex}\", the <major>.<minor> of {tag}.")
requires["annex"] = {"obeya": annex}
manifest["repo_id"] = repo_id
manifest["commit"] = commit
with open(os.path.join(out, "tehas-plugin.json"), "w", encoding="utf-8") as f:
    json.dump(manifest, f, indent=2, ensure_ascii=False)
    f.write("\n")
for path in folders:
    os.mkdir(os.path.join(out, path))
for path in files:
    shutil.copyfile(os.path.join(root, path), os.path.join(out, path))
    shutil.copymode(os.path.join(root, path), os.path.join(out, path))
# The index: every other file of the folder, the manifest among them, one
# sha256sum line each, sorted by path as bytes, ending with a newline.
lines = []
for path in sorted(["tehas-plugin.json", *files], key=str.encode):
    with open(os.path.join(out, path), "rb") as f:
        lines.append(f"{hashlib.sha256(f.read()).hexdigest()}  {path}\n")
with open(os.path.join(out, INDEX), "w", encoding="utf-8", newline="") as f:
    f.write("".join(lines))
# The list tar packs, NUL separated, from the stage's root.
with open(os.path.join(os.path.dirname(os.path.dirname(out)), "list"), "wb") as f:
    for path in ["plugin", "plugin/room", "plugin/room/" + INDEX, "plugin/room/tehas-plugin.json",
                 *("plugin/room/" + p for p in folders + files)]:
        f.write(path.encode() + b"\0")
PY
fi
install -m 0755 "$program" "$stage/tehas-obeya"
mkdir -p "$dist"
name=tehas-obeya-$tag-linux-$arch.tar.gz
# Owned by root and not writable by others whatever the checkout's umask,
# as it lands on the host. The program first, then the plugin's list.
{ printf 'tehas-obeya\0'; [ ! -f "$stage/list" ] || cat "$stage/list"; } >"$stage/all"
tar --owner=0 --group=0 --numeric-owner --mode='u+rwX,go+rX,go-w' \
  --no-recursion -czf "$dist/$name" -C "$stage" --null -T "$stage/all"
(cd "$dist" && sha256sum "$name" >"$name.sha256")
echo "$dist/$name"
if [ "$arch" = x86_64 ]; then
  requires=tehas-obeya-$tag-requires.json
  install -m 0644 "$stage/requires.json" "$dist/$requires"
  echo "$dist/$requires"
fi
