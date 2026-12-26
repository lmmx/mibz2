#!/bin/bash
S=/tmp/claude-0/s/453378708451/scratchpad; P=$S/proto; cd $P
v2(){ env DETAIL=1 PB=1.34 FB=2.29 N=180 "$@" SWEEP=1 STAGE=30 REL=t3/b2.rel COLS=16 $S/check/replay/r7 t3/b2.u32 t3/b2.idx $S/check/decide/seq 2>&1; }
fp(){ env DETAIL=1 PB=1.34 FB=2.29 N=180 "$@" SWEEP=1 REAL=$S/check/replay/real.txt STAGE=0 G=1,6,3,4,0,0,0,5 FRL=0 WH=0 $S/check/replay/r7 tfp/b2.u32 tfp/b2.idx $S/check/decide/seq 2>&1; }
while read -r l; do echo "## v2 $l"; v2 $l; echo "## fp $l"; fp $l; done
echo ALLDONE
