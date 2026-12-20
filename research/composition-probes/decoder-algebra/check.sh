#!/usr/bin/env bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
cd "$here/../../lean-bwt"
lake build
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
export LEAN_PATH="$tmp${LEAN_PATH:+:$LEAN_PATH}"
for f in "$@"; do
  lake env lean -DwarningAsError=true -R "$here" -o "$tmp/$f.olean" "$here/$f.lean"
done
