#!/usr/bin/env bash
# Build only. Time only after validating each output and its machine code.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
d=research/composition-probes/one-sided-promises
rev=3930efbd0a4510b46a3a2f3afe5f8cee68fbe504
mkdir -p target
w=$(mktemp -d "$PWD/target/slot-pledge.XXXXXX")
echo "$w"
case "${1:-a}" in
    a) arm=() ;;
    b) arm=(--cfg back_chain) ;;
    *) exit 2 ;;
esac
git archive "$rev" Cargo.toml Cargo.lock src tests examples benches | tar -x -C "$w"
touch "$w/probe-export"
python3 -B "$d/stage.py" "$w"
export CARGO_TARGET_DIR="$w/output" CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
rustc +1.99.1 -Vv >"$w/rustc"
for mode in default jcc32; do
    flags=(-C target-cpu=skylake)
    if [[ "$mode" = jcc32 ]]; then
        flags+=(-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp)
    fi
    echo "$mode" "${flags[@]}" >> "$w/rustc"
    (cd "$w"; cargo +1.99.1 rustc --locked --release --lib -- "${flags[@]}" '--check-cfg=cfg(back_chain)' "${arm[@]}")
    rustc +1.99.1 -O -C target-cpu=skylake --edition 2021 --extern "mibz2=$CARGO_TARGET_DIR/release/libmibz2.rlib" \
       -L "dependency=$CARGO_TARGET_DIR/release/deps" "$d/../cell-return-trace/main.rs" -o "$w/$mode"
    objdump -Cd "$w/$mode" > "$w/$mode.s"
done
