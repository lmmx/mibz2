#!/bin/bash
cd /home/user/mibz2; M=target/cfe-text/m; E=target/cfe-wt4/research/explorations/compressed-front-end
A="$(cat $M/files.txt)"; O="$(ls target/cfe-text/b/orders/files/*.bz2)"
bash $M/own.sh > $M/own.txt 2>&1
bash $M/ut.sh > $M/ut-full.txt 2>&1
JOIN_BUILD=$PWD/target/cfe-text/b/join python3 $E/join/tests/run.py build ours $PWD/target/cfe-text/tree > $M/exact.txt 2>&1; rm -rf target/cfe-text/b/join/compare
bash $M/exact.sh >> $M/exact.txt 2>&1
bash $M/mem1.sh > $M/mem1.txt 2>&1
for w in 2 4 10; do bash $M/memn.sh $w 0 $A $O > $M/memn-$w-0.txt 2>&1; done
for w in 2 4; do bash $M/memn.sh $w 4 $A > $M/memn-$w-4.txt 2>&1; done
echo all done
