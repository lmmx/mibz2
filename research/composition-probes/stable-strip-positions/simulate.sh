#!/usr/bin/env bash
# Deterministic instruction and branch simulation only. No host timings.
set -eu
work=$(realpath "$1")
arm=$2
layout=$3
end=$4
input=${5:-wiki}
name="$arm-sim-$layout"
out="$work/$name-$input-$end"
bin="$work/bin/$name"
test ! -e "$out.cg"
objdump -d -C --no-show-raw-insn "$bin" > "$work/$name.asm"
valgrind --tool=callgrind --dump-instr=yes --compress-strings=no --compress-pos=no \
    --cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=262144,8,64 \
    --callgrind-out-file="$out.cg" --log-file="$out.log" \
    "$bin" visit "$work/$input.bz2" "$work/$input.raw" 0 "$end" 2>"$out.check"
cat "$out.check"
