#!/usr/bin/env bash
# Build kernel_trace.rs in a throwaway worktree of TAG with the tag's worker kernel, then trace
# one block's second decode with Valgrind's Lackey and convert it to dstl 1 (stage `front` is
# the traced decode). Usage:
#   kernel_trace.sh REPO TAG KERNEL WORKTREE ONE.bz2 OUT.dstl
# e.g. kernel_trace.sh . v0.5.9 OpenCells /tmp/wt-059 /tmp/block85.bz2 /tmp/059-85.dstl
set -euo pipefail
repo=$1 tag=$2 kernel=$3 wt=$4 one=$5 out=$6
here=$(cd "$(dirname "$0")" && pwd)
if [ ! -d "$wt" ]; then git -C "$repo" worktree add --detach "$wt" "$tag" >/dev/null; fi
sed "s/KERNEL/$kernel/" "$here/kernel_trace.rs" > "$wt/examples/kernel_trace.rs"
(cd "$wt" && cargo build --release --example kernel_trace 2>&1 | grep -E "^error" && exit 1 || true)
bin="$wt/target/release/examples/kernel_trace"
tmp=$(mktemp -d)
valgrind --tool=lackey --trace-mem=yes --log-file="$tmp/lackey.log" "$bin" "$one" 2>"$tmp/stderr"
marks=$(sed -n 's/^marks \(0x[0-9a-f]*\) \(0x[0-9a-f]*\) \(0x[0-9a-f]*\).*/\1 \2 \3/p' "$tmp/stderr")
"$here/../target/release/distillate" lackey "$tmp/lackey.log" $marks "$out"
rm -rf "$tmp"
