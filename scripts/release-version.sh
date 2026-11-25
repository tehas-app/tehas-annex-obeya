# shellcheck shell=bash
# The forms of Obeya's release versions, in one place, for the release
# scripts and the two workflows. Sourced, never run.
#
# A version is X.Y.Z, an alpha X.Y.Z-alpha.N or a beta X.Y.Z-beta.N; a tag
# is a version with a v in front. A release candidate is refused (the owner,
# 2026-11-25: no rc stage). release.yml's tag filter lists the same forms
# again, as globs, since GitHub reads nothing else there.

# The stages a release may have, and the one whose tehas kit may be unsigned.
alpha_stage='-alpha\.[0-9]+'
release_stage='-(alpha|beta)\.[0-9]+'

# Whether $1 is a release version, with no v.
release_version() { [[ $1 =~ ^[0-9]+\.[0-9]+\.[0-9]+($release_stage)?$ ]]; }

# Whether $1 is a release tag: a v, then a release version.
release_tag() { [[ $1 == v* ]] && release_version "${1#v}"; }

# Whether the version or tag $1 is an alpha or a beta, published as a
# pre-release, so never the latest release.
prerelease() { [[ $1 =~ $release_stage$ ]]; }

# crates/obeya's version, as its Cargo.toml says.
crate_version() { sed -n 's/^version = "\(.*\)"$/\1/p' crates/obeya/Cargo.toml | head -1; }

# check_vendored VERSION BASE [OPTION...]: check the vendored tehas files with
# scripts/tehas.py, passing on OPTION (--again). An alpha, or a pull request
# whose base BASE is the v2 branch, may carry them unsigned from one tehas
# commit (the owner, 2026-11-24); a beta or a final needs a signed tehas
# release.
check_vendored() {
  local version=$1 base=$2
  shift 2
  if { [ "$base" = refactor/coding-standard-v2 ] || [[ $version =~ $alpha_stage$ ]]; } &&
    grep -qx unsigned vendor/tehas/MANIFEST; then
    python3 scripts/tehas.py check --branch "$@"
  else
    python3 scripts/tehas.py check "$@"
  fi
}
