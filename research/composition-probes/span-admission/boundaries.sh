#!/usr/bin/env bash
set -euo pipefail
p=research/composition-probes/span-admission
d="$1/target/release/deps"
bzip=("$d"/libbzip2-*.rlib)
[[ ${#bzip[@]} == 1 ]]
{
    cat "$p/boundaries.rs"
    echo 'use std::io::{BufRead, Write};'
    sed -n '/^struct R(/p; /^impl R {/,/^}/p; /^fn drain(/,/^}/p; /^fn bz(/,/^}/p' "$p/differential.rs"
} > "$1/boundaries.rs"
rustc --edition=2021 -C opt-level=1 -C overflow-checks=yes -L "dependency=$d" \
    --extern "mibz2=$d/libmibz2.rlib" --extern "bzip2=${bzip[0]}" \
    "$1/boundaries.rs" -o "$1/boundaries"
timeout 180 "$1/boundaries"
