#!/usr/bin/env bash
# Only plan and finish outlined. Use fresh workers for each immutable slice.
set -eu
work=$(realpath "$1")
arm=$2
layout=$3
split=$4
case "$split" in
  train) input=wiki lo=0 hi=217 ;;
  held) input=wiki lo=217 hi=18446744073709551615 ;;
  distinct) input=h06 lo=0 hi=18446744073709551615 ;;
  *) exit 2 ;;
esac
name="$arm-worker-$layout"
out="$work/$name-$split"
bin="$work/bin/$name"
test ! -e "$out.cg"
if [ ! -f "$work/$name.asm" ]; then
    objdump -d -C --no-show-raw-insn "$bin" > "$work/$name.asm"
fi
valgrind --tool=callgrind --dump-instr=yes --compress-strings=no --compress-pos=no \
    --cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=262144,8,64 \
    --callgrind-out-file="$out.cg" --log-file="$out.log" \
    "$bin" visit "$work/$input.bz2" "$work/$input.raw" "$lo" "$hi" 2>"$out.check"
cat "$out.check"
