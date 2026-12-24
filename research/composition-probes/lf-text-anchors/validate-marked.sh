#!/bin/bash
set -euo pipefail
cd "$(dirname "$(realpath "$0")")"
target=$(git rev-parse --show-toplevel)/target
for arm in direct final; do
    deps=$target/jump-$arm/target/release/deps
    rustc --edition=2021 -C opt-level=3 -L "dependency=$deps" \
        --extern mibz2="$deps/libmibz2.rlib" check_marked.rs -o "$target/marked-$arm"
done
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
python3 marked.py "$dir" > data/marked-inputs.tsv
{
    printf 'case\tmode\tcontrol_direct\ttrial_direct\thits\tresult\n'
    "$target/marked-direct" "$dir" 1
    "$target/marked-direct" "$dir" 2
    "$target/marked-final" "$dir" 12
} > data/marked-results.tsv
