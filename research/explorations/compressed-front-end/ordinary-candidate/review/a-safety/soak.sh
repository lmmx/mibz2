#!/bin/bash
# soak.sh BINARY SEEDS..: every kernel at both ends of its pages
B=$1; shift
for s in "$@"; do for m in "0 1" "1 255" "0 254"; do for w in "block 4000" "front 250" "fill 2500" "find 8000" "count 4000"; do set -- $w; nice "$B" $m $s $2 $1 2>&1 | tail -3; [ ${PIPESTATUS[0]} = 0 ] || echo "FAILED $m $s $w"; done; done; done
echo done
