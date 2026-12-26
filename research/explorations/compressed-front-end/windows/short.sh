#!/bin/sh
# usage: short.sh CORPUS BIT N...   cycles, slots and mispredicts a block of the kernel and of the shipped front, for blocks cut to N literals
# (8 traced after 8 that warm up)
c=$1; bit=$2; shift 2
for n in "$@"; do
  for k in ${K:-windows shipped}; do
    echo "$c $n $k $(CUT=$n "$(dirname "$0")/price.sh" $k $c 9 1 $bit | awk '$1==2 {printf "%.0f %.0f %.1f", $2/8, $4/8, $6/8}')"
  done
done
