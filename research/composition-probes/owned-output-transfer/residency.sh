#!/usr/bin/env bash
# One fresh process per snapshot. No clock or hardware qualification.
set -euo pipefail
bins=$(realpath "$1")
inputs=$(realpath "$2")
out=$(realpath -m "$3")
cd "$(dirname "$0")"
export RUSTUP_TOOLCHAIN=1.99.1
python3 -B identity.py "$bins"
for arm in base ring coverage ring+coverage; do
    test -s "$bins/cargo-$arm-default/release/deps/libmibz2.rlib" || { echo "finish default builds first" >&2; exit 1; }
done
mkdir "$out"
echo 'arm input len capacity workers faults major maps intersect_B other_B dirty_lo_B dirty_hi_B anon_huge_B swap_B'
for arm in base ring coverage ring+coverage; do
    lib="$bins/cargo-$arm-default/release/deps"
    rustc --edition 2021 -C opt-level=3 -C lto=fat residency.rs -L "dependency=$lib" \
        --extern "mibz2=$lib/libmibz2.rlib" -o "$out/$arm"
    for n in x4 d1200 trail decoy; do
        printf '%s %s ' "$arm" "$n"
        timeout 180 "$out/$arm" "$inputs/$n.bz2" "$inputs/$n.raw"
    done
done
