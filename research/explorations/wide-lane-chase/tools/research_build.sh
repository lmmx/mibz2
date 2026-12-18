#!/usr/bin/env bash
# build ARM BUILD -> target-ARM-BUILD ; ARM in s8q32 s12q16 s16q16 s12q32 g16q16 ; BUILD in def jcc
set -euo pipefail
arm=$1; build=$2
l=${arm#?}; l=${l%q*}; q=${arm#*q}; g=0; [ "${arm:0:1}" = g ] && g=1
rf=""; [ "$build" = jcc ] && rf="-C llvm-args=-x86-branches-within-32B-boundaries"
MIBZ2_CHASE_LANES=$l MIBZ2_CHASE_QUANTUM=$q MIBZ2_CHASE_GATHER=$g RUSTFLAGS="$rf" \
  CARGO_TARGET_DIR=/home/user/wlc-targets/$arm-$build cargo build --release -q --example ${EXAMPLE:-decode} 2>&1
