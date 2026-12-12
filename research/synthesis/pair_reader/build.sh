#!/usr/bin/env bash
set -euo pipefail
base=$(git rev-parse --show-toplevel)
d="$base/research/synthesis/pair_reader"
w=${1:?absolute scratch path}
mkdir -p "$w"
rev=12d5507aaeedc349670b2d10fdbaa901b0cfa8a0
git cat-file -e "$rev^{commit}" 2>/dev/null || git fetch -q --no-tags origin "$rev"
git -C "$base" archive "$rev" src research/inverse-floor | tar -xC "$w"
cd "$w"
flags=(--edition=2021 -C opt-level=3 -C codegen-units=1 -C target-cpu=skylake)
build(){
 local name=$1
 shift
 rustc "${flags[@]}" "$@" --cfg 'feature="pooled-division"' --crate-name mibz2 --crate-type rlib src/lib.rs -o "lib$name.rlib"
 rustc "${flags[@]}" "$d/../diagonal/bench.rs" --extern mibz2="lib$name.rlib" -o "$name"
}
python3 "$d/adapt.py" "${2:-pages}"
case "${2:-pages}" in
control) build tour_sk;;
epoch) build epoch_sk;;
inline) python3 "$d/inline.py"; build line_sk;;
audit) build pair_check --cfg audit --cfg confirm -C overflow-checks=yes
       build pad_check --cfg audit --cfg confirm --cfg padded -C overflow-checks=yes;;
pages) build pair_sk
       build pad_sk --cfg padded;;
*) exit 2;;
esac
