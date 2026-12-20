#!/usr/bin/env bash
# stdout is exclusively the checked ground rewrite relation.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
cd "$here/../../lean-bwt"
lake build >&2
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
export LEAN_PATH="$tmp${LEAN_PATH:+:$LEAN_PATH}"
for f in Decoder Laws Program Stream; do
  lake env lean -DwarningAsError=true -R "$here" -o "$tmp/$f.olean" "$here/$f.lean" >&2
done
lake env lean -DwarningAsError=true --run "$here/Export.lean" "$@" > "$tmp/export"
for name in edges Decoder.correct Decoder.stream_split; do
  grep -Fx "'$name' depends on axioms: [propext, Classical.choice, Quot.sound]" "$tmp/export" >&2
done
grep -v 'depends on axioms:' "$tmp/export"
