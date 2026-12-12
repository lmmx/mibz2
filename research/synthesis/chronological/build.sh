#!/usr/bin/env bash
set -euo pipefail
w=${1:?absolute scratch}
base=$(git rev-parse --show-toplevel)
d=$base/research/synthesis/chronological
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
 build ordinal_check --cfg audit -C overflow-checks=yes
 build chron_check --cfg audit -C overflow-checks=yes --cfg chron
 ;;
all)
 python3 "$d/adapt.py"
 build ordinal_sk
 build chron_sk --cfg chron
 build raw_sk --cfg idle
 build cursor_sk --cfg idle --cfg chron
 ;;
base)
 python3 "$d/../replication/adapt.py"
 build tour_sk
 ;;
esac
