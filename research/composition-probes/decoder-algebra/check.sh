#!/usr/bin/env bash
# stdout is exclusively the checked ground rewrite relation.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
cd "$here/../../lean-bwt"
lake build >&2
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
export LEAN_PATH="$tmp:$(lake env printenv LEAN_PATH)"

# Prefer the local proof library. Before the sibling PR lands, import its
# exact tree into a temporary module root, without changing the checkout.
pin=998e47f1e3842c5e3c43060e8ab4f9e17e8f0466
obs=LeanBwt/Observability
if [[ ! -d $obs ]]; then
  if ! git cat-file -e "$pin^{commit}" 2>/dev/null; then
    git fetch --no-tags --no-write-fetch-head origin "$pin" >&2
  fi
  mkdir -p "$tmp/$obs"
  ln -s "$PWD"/.lake/build/lib/lean/LeanBwt/*.* "$tmp/LeanBwt/"
  git -C ../.. archive "$pin:research/lean-bwt/$obs" | tar -x -C "$tmp/$obs"
  for f in Basic ChaseSpelling FrontRigidity InductionWiring Pass1Induction WiringChase; do
    lean -DwarningAsError=true -R "$tmp" -o "$tmp/$obs/$f.olean" "$tmp/$obs/$f.lean" >&2
  done
fi
for f in Decoder Laws Settlement Separation Synchronize Lanes TapeAudit FlatPairs GraphView Program PaidPairs Stream Audit Refinements; do
  lean -DwarningAsError=true -R "$here" -o "$tmp/$f.olean" "$here/$f.lean" >&2
done
lean -DwarningAsError=true --run "$here/Export.lean" "$@" > "$tmp/export"
if grep -Eq 'sorryAx|_native|ofReduceBool' "$tmp/export"; then exit 1; fi
for name in edges Paid.laws Decoder.FlatPairs.paid Decoder.FlatPairs.through_crc Decoder.Lane.lane_law Decoder.Lane.glue_eq Decoder.Lane.bytes_coarsest Decoder.correct Decoder.stream_split Decoder.payload; do
  grep -Fx "'$name' depends on axioms: [propext, Classical.choice, Quot.sound]" "$tmp/export" >&2
done
grep -v -E 'depends on axioms:|does not depend on any axioms' "$tmp/export"
