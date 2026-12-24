#!/bin/bash
# caps CORE REPS FILE.. : arms rotated by repeat
S=${WORK:?set WORK to the scratch directory}; core=$1; reps=$2; shift 2
A=(0 27 30 33 36 40)
for f; do b=$(basename $f .bz2); for ((r=0;r<reps;r++)); do for i in 0 1 2 3 4 5; do a=${A[$(((i+r)%6))]}; c=$a; [ $a = 27 ] && c=0; [ $a = 0 ] && unset SCR_ONCE || export SCR_ONCE=1
SCR_CAP=$c SCR_LOG=1 taskset -c $core $S/tgt/release/examples/scr $f 1 1 0 2> $S/k4/$b.$a.$r >/dev/null; done; done; done
