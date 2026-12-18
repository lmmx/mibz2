#!/bin/bash
# Reuse the current control's built dev crates after cargo test --lib on A.
# The two ordered workers can check their libraries independently.
set -euo pipefail
W=$PWD/target/wide
deps=$W/test-target/debug/deps
a=( "$deps"/libbzip2-*.rlib )
b=( "$deps"/libpbz2-*.rlib )
native=( "$W"/test-target/debug/build/bzip2-sys-*/out/lib )
cd "$W/$1-base-tests"
CARGO_MANIFEST_DIR=$PWD CARGO_PKG_VERSION=0.5.31 rustc --edition=2021 --crate-name mibz2 --test src/lib.rs \
    -Copt-level=3 -Cdebug-assertions=yes -Coverflow-checks=yes -Ccodegen-units=4 \
    --cfg 'feature="out-scratch-flat"' --cfg 'feature="arm-ind"' \
    -L "dependency=$deps" -L "native=$native" --extern "bzip2=$a" --extern "pbz2=$b" \
    -o worker-tests
./worker-tests --test-threads=2 open:: placed:: whole:: pooled:: read::in_memory_tests::
