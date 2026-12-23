#!/bin/bash
# paired rounds, order rotated: ctl2 is a second control (A/A)
S=${WORK:?set WORK to the scratch directory}; f=$1; cap=$2; n=$3
B=($S/tgt4 $S/tgt2 $S/tgt3 $S/tgt4); N=(ctl once cap30 ctl2)
for ((r=0;r<n;r++)); do for i in 0 1 2 3; do k=$(((i+r)%4)); echo -e "$r\t${N[$k]}\t$(${B[$k]}/release/examples/t4 $f 4 $cap)"; done; done
