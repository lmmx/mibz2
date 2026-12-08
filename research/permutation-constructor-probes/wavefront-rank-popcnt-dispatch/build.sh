#!/usr/bin/env bash
set -euo pipefail
export RUSTUP_TOOLCHAIN=1.99.1
unset RUSTFLAGS CARGO_BUILD_RUSTFLAGS CARGO_ENCODED_RUSTFLAGS
M=/home/user/mibz2/research/permutation-constructor-probes/wavefront-rank-popcnt-dispatch/Cargo.toml
b() { id=$1; feat=$2; flags=$3
  if [ -n "$flags" ]; then export RUSTFLAGS="$flags"; else unset RUSTFLAGS; fi
  cargo build --release --locked --manifest-path $M --target-dir /tmp/wf/t-$id $feat -q
  cp /tmp/wf/t-$id/release/wavefront-rank-popcnt-dispatch /tmp/wf/bin-$id
}
b A_base "" ""
b B_popcnt "" "-C target-feature=+popcnt"
b C_native "" "-C target-cpu=native"
b D_bytecum "--features bytecum" ""
b E_bytecum_native "--features bytecum" "-C target-cpu=native"
sha256sum /tmp/wf/bin-*
