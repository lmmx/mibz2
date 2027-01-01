#!/usr/bin/env bash
# Usage from repo root: build.sh dest source-pin layout
set -euo pipefail
dest=$(realpath -m "$1")
mkdir -p "$dest"
git archive "$2" Cargo.toml Cargo.lock rust-toolchain.toml README.md src examples benches tests | tar -xC "$dest"
cd "$dest"
# Only the child harness changes, outside its timer. No edits to either library.
python3 - <<'PY'
from pathlib import Path
p = Path("examples/ab.rs")
s = p.read_text()
old = 'child(arm, args[2].parse().unwrap(), &args[3], hold)'
assert s.count(old) == 1
p.write_text(s.replace(old, '''if let Ok(n) = std::env::var("VM_PHYS") {
                let m = mibz2::parallel::Machine::of(n.parse().unwrap(), 1, 20 << 20);
                mibz2::parallel::with_machine(m, || child(arm, args[2].parse().unwrap(), &args[3], hold))
            } else {
                child(arm, args[2].parse().unwrap(), &args[3], hold)
            }'''))
PY
export RUSTFLAGS=''
if [[ $3 == J ]]; then
    export RUSTFLAGS='-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp'
fi
rustc -Vv
cargo build --locked --offline --release --example ab
sha256sum target/release/examples/ab
