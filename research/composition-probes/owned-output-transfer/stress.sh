#!/usr/bin/env bash
# Differentially replay late failures against the separately built base.
set -euo pipefail
bins=$(realpath "$1")
out=$(realpath -m "$2")
cd "$(dirname "$0")"
export RUSTUP_TOOLCHAIN=1.99.1
python3 -B identity.py "$bins"
for arm in base ring coverage ring+coverage; do
    test -s "$bins/cargo-$arm-default/release/deps/libmibz2.rlib" || { echo "finish default builds first" >&2; exit 1; }
done
mkdir "$out"
for arm in base ring coverage ring+coverage; do
    lib="$bins/cargo-$arm-default/release/deps"
    refs=("$lib"/libbzip2-*.rlib)
    [[ ${#refs[@]} == 1 && -s ${refs[0]} ]]
    rustc --edition 2021 -C opt-level=3 -C lto=fat edges.rs -L "dependency=$lib" \
        --extern "mibz2=$lib/libmibz2.rlib" --extern "bzip2=${refs[0]}" -o "$out/$arm"
    timeout 180 "$out/$arm" > "$out/$arm.txt"
    cmp "$out/base.txt" "$out/$arm.txt"
    printf '%s ' "$arm"
    tail -n 1 "$out/$arm.txt"
done
(cd "$out" && sha256sum *.txt)
