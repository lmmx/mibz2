#!/usr/bin/env bash
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
HERE="$ROOT/research/inmem-lent-lifecycle"
OUT="$ROOT/target/inmem-probe"
mkdir -p "$OUT/bin"

build_pin() {
    local label=$1
    local rev=$2
    local flags=$3
    local work="$OUT/src/$label"
    echo "=== building $label ($rev) [$flags] ==="
    rm -rf "$work"
    mkdir -p "$work/src/bin"
    if [[ $rev == "WORKTREE" ]]; then
        cp "$ROOT/Cargo.toml" "$ROOT/Cargo.lock" "$ROOT/README.md" "$work/"
        cp -r "$ROOT/src" "$work/src_orig"
        rm -rf "$work/src"
        mv "$work/src_orig" "$work/src"
        mkdir -p "$work/src/bin"
        cp -r "$ROOT/benches" "$ROOT/examples" "$ROOT/tests" "$work/"
    else
        git -C "$ROOT" archive "$rev" Cargo.toml Cargo.lock README.md src benches examples tests | tar -x -C "$work"
        mkdir -p "$work/src/bin"
    fi
    cp "$HERE/probe.rs" "$work/src/bin/inmem_probe.rs"
    (
        cd "$work"
        # shellcheck disable=SC2086
        cargo build --release --locked --target-dir "$OUT/build/$label" $flags --bin inmem_probe
    )
    cp "$OUT/build/$label/release/inmem_probe" "$OUT/bin/$label"
    rm -rf "$work"
}

build_pin master WORKTREE ""
build_pin v0538_feats WORKTREE "--no-default-features --features atlas-elim-bm8,atlas-magic-avx2,atlas-settle-v6,front-ranks,out-scratch-flat,par-fused,retained-ranks,worker-kernel-stack"
build_pin pin_6efb039e 6efb039ecb2ed8d5ecc57b51a078aac3f16a36de "--no-default-features --features par-fused,worker-kernel-stack,split-flatq"
build_pin pin_b607368c b607368cb83d9449b9428da01ed86b6e6b2c4481 "--no-default-features --features par-fused,worker-kernel-stack,split-flatq,retained-ranks"
echo "=== built all 4 binaries ==="
ls -lh "$OUT/bin/"
