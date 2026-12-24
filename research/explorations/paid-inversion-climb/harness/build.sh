#!/usr/bin/env bash
# build.sh STAGED LAYOUT: build examples/pic_call of the staged copy STAGED alone, release
# profile (fat LTO, one codegen unit, as shipped), default features; LAYOUT = default | jcc32
# (Intel JCC-erratum 32-byte branch alignment, the control frontier/DECODER.md asks for).
# One target directory per layout is shared by every arm, so unchanged dependencies and the
# toolchain's std are never rebuilt; builds are serial (one compiler), and the executable is
# copied out to STAGED/pic_call-LAYOUT, whose path is printed.
set -euo pipefail
dir=$(cd "$1" && pwd); layout=$2
case "$layout" in
  default) flags="" ;;
  jcc32) flags="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp" ;;
  *) echo "layout: default | jcc32" >&2; exit 2 ;;
esac
tgt=/home/user/scratch/pic/target-$layout
exec 9>"$tgt.lock"; flock 9
cd "$dir"
RUSTFLAGS="$flags" CARGO_TARGET_DIR="$tgt" cargo build -q --release --example pic_call >&2
cp "$tgt/release/examples/pic_call" "$dir/pic_call-$layout"
echo "$dir/pic_call-$layout"
