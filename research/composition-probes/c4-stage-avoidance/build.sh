#!/bin/bash
set -euo pipefail
P=$(cd "$(dirname "$0")" && pwd)
W=$(realpath -m "$1")
python3 "$P/export.py" "$W/source"
J='-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp'
one() (
    cd "$W/source"
    RUSTFLAGS="$2" cargo +1.99.1 build --offline --locked --release --example c4probe -j 2 --target-dir "$W/$1"
    sha256sum "$W/$1/release/examples/c4probe"
)
one D '' > "$W/D.log" 2>&1 &
a=$!
one J "$J" > "$W/J.log" 2>&1 &
b=$!
status=0
wait "$a" || status=$?
wait "$b" || status=$?
cat "$W/D.log" "$W/J.log"
exit "$status"
