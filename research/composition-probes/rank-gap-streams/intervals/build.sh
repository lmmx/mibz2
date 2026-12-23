#!/usr/bin/env bash
# The source tree used by the preceding counts must be a pinned split-stack export.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
[[ $(rustc -V) == 'rustc 1.99.1 '* ]]
stack=$1
dest=$2
mkdir -p "$dest"
for b in default jcc32; do
    flags=()
    if [[ $b == jcc32 ]]; then
        flags=(-C llvm-args=-x86-branches-within-32B-boundaries)
    fi
    rustc --edition=2021 -D warnings -O -C codegen-units=1 "${flags[@]}" \
        "$here/scatter.rs" --extern "mibz2=$stack/target/release/libmibz2.rlib" \
        -o "$dest/interval-$b"
done
