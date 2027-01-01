#!/bin/bash
# Use the same untouched decoder export and pinned flags as the control.
set -euo pipefail
P=$(cd "$(dirname "$0")" && pwd)
W=$(realpath "$1")
export MIBZ2_X4_CORPUS="$(realpath "$2")/wikidata-x4.bz2"
export MIBZ2_X4_EXPECT_PROGRAMS=932
J='-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp'
check_layout() (
    cd "$W/stock"
    export RUSTFLAGS="$2"
    args=(--release --locked --target-dir "$W/stock-$1" -j 1)
    taskset -c 0-3 cargo +1.99.1 test "${args[@]}" --lib -- --test-threads 2 > "$P/data/tests-$1.txt" 2>&1
    taskset -c 0-3 cargo +1.99.1 test "${args[@]}" --lib wikidata_x4_programs_accepted \
        -- --ignored --nocapture > "$P/data/programs-$1.txt" 2>&1
)
check_layout D "" &
first=$!
check_layout J "$J" &
second=$!
status=0
wait "$first" || status=$?
wait "$second" || status=$?
exit "$status"
