#!/usr/bin/env bash
set -euo pipefail
a=$1
out=$2
sym=$(nm "$W/$a-direct" | awk '/indexed4meet$/{print $3}')
test -n "$sym"
objdump -d -Mintel --no-show-raw-insn --disassemble="$sym" "$W/$a-direct" >"$out-asm.txt"
test ! -e "$out-instr.cg.gz"
valgrind --tool=callgrind --dump-instr=yes --cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=2097152,16,64 --callgrind-out-file="$W/$a.asm.cg" "$W/$a-direct" "$W/train.bz2" - 1 1 1 >"$out-instr.out" 2>"$out-instr.log"
gzip -nc "$W/$a.asm.cg" >"$out-instr.cg.gz"
grep -E '^events:|^positions:|^summary:|^totals:' "$W/$a.asm.cg"
