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
if [ "${AMEND2:-0}" != 1 ]; then
b A_base "" ""
b B_popcnt "" "-C target-feature=+popcnt"
b C_native "" "-C target-cpu=native"
b D_bytecum "--features bytecum" ""
b E_bytecum_native "--features bytecum" "-C target-cpu=native"
sha256sum /tmp/wf/bin-*
fi
# Second amendment (INVESTIGATION.md §5): skylake stand-ins for C/E under valgrind, and the repair.
if [ "${AMEND2:-0}" = 1 ]; then
  b C_skl "" "-C target-cpu=skylake"
  b E_skl "--features bytecum" "-C target-cpu=skylake"
  b F_swarcum "--features swarcum" ""
  sha256sum /tmp/wf/bin-C_skl /tmp/wf/bin-E_skl /tmp/wf/bin-F_swarcum
fi
