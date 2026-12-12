#!/usr/bin/env bash
set -euo pipefail
w=${1:?absolute path}
base=$(git rev-parse --show-toplevel)
d=$base/research/synthesis/arming
rev=12d5507aaeedc349670b2d10fdbaa901b0cfa8a0
git -C "$base" cat-file -e "$rev^{commit}" 2>/dev/null || git -C "$base" fetch -q --no-tags origin "$rev"
mkdir -p "$w"
git -C "$base" archive "$rev" src research/inverse-floor/order.rs research/inverse-floor/view.rs |tar -xC "$w"
cd "$w"
flags=(--edition=2021 -C opt-level=3 -C codegen-units=1 -C target-cpu=skylake -Aunused)
build(){
 local name=$1
 shift
 rustc "${flags[@]}" "$@" --cfg 'feature="pooled-division"' --crate-name mibz2 --crate-type rlib src/lib.rs -o "lib$name.rlib"
 rustc "${flags[@]}" "$d/../diagonal/bench.rs" --extern mibz2="lib$name.rlib" -o "$name"
}
case "${2:-all}" in
audit)
 python3 "$d/adapt.py"
 build tape_check --cfg audit -C overflow-checks=yes
 build late_check --cfg audit -C overflow-checks=yes --cfg late
 ;;
all)
 python3 "$d/adapt.py"
 build tape_sk
 build late_sk --cfg late
 build idle_sk --cfg idle
 ;;
base)
 build open_sk
 python3 "$d/../replication/adapt.py"
 build tour_sk
 ;;
esac
