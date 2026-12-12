#!/usr/bin/env bash
set -euo pipefail
base=$(git rev-parse --show-toplevel)
d="$base/research/synthesis/move_reader"
w=${1:?absolute scratch path}
mkdir -p "$w"
rev=12d5507aaeedc349670b2d10fdbaa901b0cfa8a0
git cat-file -e "$rev^{commit}" 2>/dev/null || git fetch -q --no-tags origin "$rev"
git -C "$base" archive "$rev" src research/inverse-floor/order.rs research/inverse-floor/view.rs | tar -xC "$w"
cd "$w"
flags=(--edition=2021 -C opt-level=3 -C codegen-units=1 -C target-cpu=skylake -Aunused)
build(){
 local name=$1
 shift
 rustc "${flags[@]}" "$@" --cfg 'feature="pooled-division"' --crate-name mibz2 --crate-type rlib src/lib.rs -o "lib$name.rlib"
 rustc "${flags[@]}" "$d/../diagonal/bench.rs" --extern mibz2="lib$name.rlib" -o "$name"
}
common=(--cfg 'feature="mtf-fold"')
case "${2:-trial}" in
control)
 build open_sk
 python3 "$d/patch.py" control
 build tour_sk
 build fold_sk "${common[@]}"
 ;;
audit)
 python3 "$d/patch.py" trial
 build wide_check "${common[@]}" --cfg audit --cfg confirm -C overflow-checks=yes
 build slim_check "${common[@]}" --cfg audit --cfg confirm --cfg slim -C overflow-checks=yes
 ;;
trial)
 python3 "$d/patch.py" trial
 build wide_sk "${common[@]}"
 build slim_sk "${common[@]}" --cfg slim
 ;;
*) exit 2;;
esac
