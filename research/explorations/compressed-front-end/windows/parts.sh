#!/bin/sh
# usage: parts.sh   the same two blocks by part, from a build with marks (which cost about 60 k cycles on the cargo block).
# 10 structure, 11 transpositions, 12 the trace of a first batch, 13 windows with what is woven in, records and the list, 16 the rest of a batch
d=$(cd "$(dirname "$0")" && pwd); root=$(cd "$d/../../../.." && pwd)
(cd "$d" && CARGO_TARGET_DIR=$root/target/cfe-windows/build-parts cargo build -j 2 --release --features parts 2>&1 | grep -v "Compiling\|Finished\|^$")
BUILD=$root/target/cfe-windows/build-parts "$d/pair.sh" "$@"
