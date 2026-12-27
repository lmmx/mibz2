#!/bin/bash
export VALGRIND_OPTS=--vex-guest-chase=no
cd /home/user/mibz2/target/cfe-wave3/merge
W=/home/user/mibz2/corpora/wikidata.bz2; S=/home/user/mibz2/target/cfe-sim/release; L=/home/user/mibz2/target/cfe/wikidata.blocks
for b in 29 71 95 143 164 186 235 255 278 301 348 371 387 409; do
 [ -f t/$b.t ] && continue
 bit=$(awk -v b=$b '$1==b{print $3}' $L); prev=$(awk -v b=$b '$1<b && $4>3200{x=$3}END{print x}' $L)
 nice -n 12 $S/trace t/tmp.t b/release/drive $W 9 1 $prev $bit > t/$b.log 2>&1 && mv t/tmp.t t/$b.t
done
echo done
