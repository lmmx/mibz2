#!/bin/bash
# Run from the repository root, with the pinned toolchain.
set -euo pipefail
P=research/composition-probes/worker-survival-safe-stack
U=$PWD/target/legacy/target/worker-survival
T=target/simd-cert-2l/corpus
case "$1" in
  stage)
    mkdir -p target/legacy
    git archive 9a8eecd7db23414e8abb05f2669be5d58621fcd5 \
      src Cargo.toml Cargo.lock rust-toolchain.toml README.md tests examples benches | tar -x -C target/legacy
    git archive 0afb91df225e825b255f84c2504c98478089ca02 "$P" | tar -x -C target/legacy
    python3 "target/legacy/$P/stage.py" --variant default --arms full_safe --with-placed --test
    python3 "target/legacy/$P/stage.py" --variant jcc32 --arms stock wspell --with-placed
    ;;
  gate)
    export RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"
    for a in stock wspell; do
      src="$U/src-stock-placed"
      features=with-placed
      if [[ $a == wspell ]]; then
        src="$U/src-overlay-placed"
        features=arm-wspell,with-placed
      fi
      cp "$P/direct/legacy_gate.rs" "$src/src/bin/gate.rs"
      (cd "$src"; cargo build --release --locked --target-dir "$U/build-jcc32" --bin gate --features "$features")
      cp "$U/build-jcc32/release/gate" "$U/bins/gate-$a"
    done
    ;;
  run)
    out="${2:-$P/direct/raw/legacy-jcc.tsv}"
    test ! -e "$out"
    python3 "target/legacy/$P/bench.py" run --variant jcc32 --arms stock wspell \
      --placed --workers 2 --route bz_pool --rounds 6 --seed 3499 \
      --corpus "$T/wikidata_x4.bz2" --out "$out"
    ;;
  *) exit 2 ;;
esac
