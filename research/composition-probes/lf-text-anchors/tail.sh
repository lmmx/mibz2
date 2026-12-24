#!/bin/bash
# Preserve complete blocks of the original stream, rewriting just wrapper bits.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
src=$1
ref=$2
out=$3
[[ $(sha256sum "$src" | cut -c1-64) == cfa7f4a454f3a2080f240ef02a989baf57529113d2c02cba9c69e7afb1d92b00 ]]
[[ $(sha256sum "$ref" | cut -c1-64) == 91036a885aaad4f9ee23ab778e352c24e73000d70bf040d51735db34356e9a6f ]]
git show b48edda38aa1e0ad51d221862831153ac2708dcf:examples/cut.rs | sed \
    -e 's/let spans = \&spans\[\.\.keep\];/assert_eq!(spans.len(),3532);let spans = \&spans[3276..keep];let keep=spans.len();/' \
    -e '/assert_eq!(start, 32,/d' > target/suffix.rs
rustc --edition=2021 -O -L dependency=target/release/deps \
    --extern mibz2=target/release/libmibz2.rlib target/suffix.rs -o target/suffix
target/suffix "$src" "$out.bz2" 3532
bzip2 -dc "$out.bz2" > "$out.raw"
tail -c "$(stat -c%s "$out.raw")" "$ref" | cmp - "$out.raw"
sha256sum "$out.bz2" "$out.raw"
