#!/bin/bash
# the frozen tree: memory at one worker and at several, the reviewers' schedules, the pool's faults, prices' builds
cd /home/user/mibz2; T=target/cfe-text; M=$T/m; E=target/cfe-wt4/research/explorations/compressed-front-end
A="$(cat $M/files.txt)"; O="$(ls $T/b/orders/files/*.bz2)"
( cd $T/tree; CARGO_TARGET_DIR=/home/user/mibz2/$T/b/t cargo test --offline --release -j 2 --no-default-features --lib 2>&1 | grep -E "^test result|^test .* FAILED|^error"; rm -rf ../b/t ) > $M/suite-bare.txt 2>&1
bash $E/fused/memory/build.sh $T/b/mem ours=$PWD/$T/tree > /dev/null 2>&1; rm -rf $T/b/mem/target-* $T/b/mem/tree-ours
bash $M/mem1.sh > $M/mem1.txt 2>&1
for w in 2 4 10; do bash $M/memn.sh $w 0 $A $O > $M/memn-$w-0.txt 2>&1; done
(cd $M; python3 turned.py t-new; cd tool; CARGO_TARGET_DIR=/home/user/mibz2/$T/b/tool cargo build --offline --release > /dev/null 2>&1; cp ../../b/tool/release/tool ../tool-new; rm -rf ../../b/tool)
bash $M/own.sh > $M/own.txt 2>&1
for w in 2 4; do bash $M/memn.sh $w 4 $A > $M/memn-$w-4.txt 2>&1; done
echo all done
