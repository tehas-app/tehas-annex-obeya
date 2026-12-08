# shellcheck shell=bash
# The forms of Obeya's release versions, in one place, for the release
# scripts and the two workflows. Sourced, never run.
#
# A version is X.Y.Z, an alpha X.Y.Z-alpha.N, a beta X.Y.Z-beta.N or a
# release candidate X.Y.Z-rc.N; a tag is a version with a v in front. The
# owner's answers of 2026-11-29 on release candidates replace their "no rc"
# of 2026-11-25 (tehas-8d's ruling, 2026-11-29). release.yml's tag filter
# lists the same forms again, as globs, since GitHub reads nothing else
# there; pack-release_test.sh fails when the two list different stages.

# The stages a release may have, and the one whose tehas kit may be unsigned.
alpha_stage='-alpha\.[0-9]+'
release_stage='-(alpha|beta|rc)\.[0-9]+'

# The stages that may be released without the Kani proofs (std4,
# repository conventions section 7): an alpha and a beta. A release
# candidate and a final need a run in which every proof passed.
unproved_stage='-(alpha|beta)\.[0-9]+'

# Whether the tag or version $1 may be released without the proofs.
proofs_optional() { [[ $1 =~ $unproved_stage$ ]]; }

# Whether $1 is a release version, with no v.
release_version() { [[ $1 =~ ^[0-9]+\.[0-9]+\.[0-9]+($release_stage)?$ ]]; }

# Whether $1 is a release tag: a v, then a release version.
release_tag() { [[ $1 == v* ]] && release_version "${1#v}"; }

# Whether the version or tag $1 is an alpha, a beta or a release candidate,
# published as a pre-release, so never the latest release.
prerelease() { [[ $1 =~ $release_stage$ ]]; }

# crates/obeya's version, as its Cargo.toml says.
crate_version() { sed -n 's/^version = "\(.*\)"$/\1/p' crates/obeya/Cargo.toml | head -1; }

# check_vendored VERSION BASE [OPTION...]: check the vendored tehas files with
# scripts/tehas.py, passing on OPTION (--again). An alpha, or a pull request
# whose base BASE is the v2 branch, may carry them unsigned from one tehas
# commit (the owner, 2026-11-24); a beta, a release candidate (tehas-8d's
# ruling, 2026-11-29) or a final needs a signed tehas release.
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
