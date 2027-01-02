#!/bin/bash
set -eu
P=$(cd "$(dirname "$0")" && pwd)
W=$1
J='-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp'
for arm in "${@:2}"; do
    python3 "$P/export.py" "$W/$arm" "$arm"
    cp "$P/reader.rs" "$W/$arm/examples/reader.rs"
    for layout in D J; do
        flags=
        if test "$layout" = J; then flags=$J; fi
        (cd "$W/$arm" && RUSTFLAGS="$flags" cargo +1.99.1 build --locked --release --example reader --target-dir "$W/$arm-$layout")
    done
done
