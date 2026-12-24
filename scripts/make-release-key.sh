#!/usr/bin/env bash
# The owner's one-time steps 1 and 2 of docs/releasing.md in one run: make
# Obeya's release key pair with minisign, store the secret half and the public
# half in tehas-app/tehas-annex-obeya's settings on GitHub, and print the
# public half for the settings repository (step 3).
#
#   scripts/make-release-key.sh [KEY_DIR]
#
# KEY_DIR defaults to ~/.minisign. The secret key is written there as
# obeya-minisign.key, 0600, and goes to GitHub on standard input only, so it
# is never on a command line or in a log. Refuses to overwrite a key that is
# already there.
#
# It asks for the key's password twice, and gives it to minisign and to gh
# on standard input, so it is never on a command line. Needs minisign
# 0.12 and gh signed in with rights to set the repository's secrets and
# variables. Exit: 0 done, 1 a step failed, 64 bad use.
set -euo pipefail

repo=tehas-app/tehas-annex-obeya
dir=${1:-$HOME/.minisign}
[ $# -le 1 ] || { echo "usage: scripts/make-release-key.sh [KEY_DIR]" >&2; exit 64; }

command -v minisign >/dev/null || { echo "minisign is not installed (for example: sudo apt install minisign)" >&2; exit 1; }
command -v gh >/dev/null || { echo "gh is not installed" >&2; exit 1; }
gh auth status >/dev/null 2>&1 || { echo "gh is not signed in" >&2; exit 1; }

sec=$dir/obeya-minisign.key
pub=$dir/obeya-minisign.pub
if [ -e "$sec" ] || [ -e "$pub" ]; then
  echo "a key is already at $dir; move it away first to make a new one" >&2
  exit 1
fi

umask 077
mkdir -p "$dir"
# The password is asked for twice and compared, then given to minisign and
# to gh on standard input, so the key and the secret cannot differ.
IFS= read -rsp "The key's password: " password && echo
IFS= read -rsp "The same password again: " again && echo
[ -n "$password" ] || { echo "a release key needs a password" >&2; exit 1; }
[ "$password" = "$again" ] || { echo "the two passwords differ" >&2; exit 1; }
printf '%s\n%s\n' "$password" "$password" | minisign -G -p "$pub" -s "$sec" >/dev/null
chmod 600 "$sec"

gh secret set OBEYA_MINISIGN_SECRET_KEY --env release --repo "$repo" <"$sec"
printf '%s' "$password" | gh secret set OBEYA_MINISIGN_PASSWORD --env release --repo "$repo"
unset password again
gh variable set OBEYA_MINISIGN_PUBLIC_KEY --repo "$repo" <"$pub"

echo "Stored the secrets OBEYA_MINISIGN_SECRET_KEY and OBEYA_MINISIGN_PASSWORD and the variable OBEYA_MINISIGN_PUBLIC_KEY in $repo."
echo "They are secrets of the environment release. If the repository has secrets of these names too, delete those (docs/releasing.md, step 2)."
echo "The secret key stays at $sec; keep it with your other secrets."
echo "Commit this public key to the settings repository as industry/obeya-minisign.pub:"
echo
cat "$pub"
