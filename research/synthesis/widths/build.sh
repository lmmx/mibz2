#!/usr/bin/env bash
set -euo pipefail
base=$(git rev-parse --show-toplevel)
d="$base/research/synthesis/widths"
w=${1:?absolute scratch path}
mkdir -p "$w"
rev=12d5507aaeedc349670b2d10fdbaa901b0cfa8a0
git cat-file -e "$rev^{commit}" 2>/dev/null || git fetch -q --no-tags origin "$rev"
git -C "$base" archive "$rev" src research/inverse-floor/order.rs research/inverse-floor/view.rs | tar -xC "$w"
cd "$w"
flags=(--edition=2021 -C opt-level=3 -C codegen-units=1 -A unused)
build(){
 local name=$1
 shift
 rustc "${flags[@]}" "$@" --cfg 'feature="pooled-division"' --crate-name mibz2 --crate-type rlib src/lib.rs -o "lib$name.rlib"
 rustc "${flags[@]}" "$d/../diagonal/bench.rs" --extern mibz2="lib$name.rlib" -o "$name"
}
python3 "$d/adapt.py"
if [ "$#" -gt 1 ]; then
  shift
  build "$@"
else
  build study --cfg audit
  build own --cfg unique --cfg audit
  build flat
  build unique --cfg unique
fi
