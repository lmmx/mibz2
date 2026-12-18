#!/bin/bash
# Isolated post-selection unit tests of the same addressed implementation.
set -euo pipefail
D=$(dirname "$0")
W=$PWD/target/wide
PYTHONPATH="$D" python3 -c 'from build import build; build("A", "boundary", stage_tests=True)'
dst=$W/A-boundary-tests
cat "$D"/seal_tests.rs >> "$dst/src/open/endpoint/out_scratch_flat.rs"
cat "$D"/spell_tests.rs >> "$dst/src/open/out_tail_tour.rs"
deps=$W/test-target/debug/deps
a=( "$deps"/libbzip2-*.rlib )
b=( "$deps"/libpbz2-*.rlib )
native=( "$W"/test-target/debug/build/bzip2-sys-*/out/lib )
cd "$dst"
CARGO_MANIFEST_DIR=$PWD CARGO_PKG_VERSION=0.5.31 rustc --edition=2021 --crate-name mibz2 --test src/lib.rs \
    -Copt-level=0 -Cdebug-assertions=yes -Coverflow-checks=yes -Ccodegen-units=1 \
    --cfg 'feature="out-scratch-flat"' \
    -L "dependency=$deps" -L "native=$native" --extern "bzip2=$a" --extern "pbz2=$b" \
    -o boundary-tests
./boundary-tests --test-threads=1 addressed_boundaries
