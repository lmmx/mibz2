#!/bin/bash
# LL = 2 MiB, 16 way: a tenth of the i9's 20 MB; D1 32 KiB 8 way as on the i9
S=${WORK:?set WORK to the scratch directory}; mkdir -p $S/sim
j(){ timeout 110 valgrind --tool=callgrind --cache-sim=yes --D1=32768,8,64 --LL=$4,16,64 --simulate-wb=yes --callgrind-out-file=$S/sim/$1.out $S/tgt/release/examples/scr $S/c/$2 1 1 $3 > $S/sim/$1.txt 2> $S/sim/$1.err; }
"$@"
