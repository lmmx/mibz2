#!/bin/bash
# memory of the frozen tree
renice -n 10 $$ > /dev/null; export PYTHONDONTWRITEBYTECODE=1
cd /home/user/mibz2; T=target/cfe-text; M=$T/m; W=$T/w; E=target/cfe-wt4/research/explorations/compressed-front-end; S=$PWD/target/cfe-rc1/stock
A="$(cat $M/files.txt)"; O="$(ls $T/b/orders/files/*.bz2)"; F=$T/b-memory/files
for f in $A; do [ -e $f ] || { echo "missing $f" >> $W/x2-missing.txt; }; done; [ -e $W/x2-missing.txt ] && exit 1
(export JOIN_BUILD=$PWD/$T/b/join; echo "== files ($(wc -l < $M/files.txt))"; python3 $E/join/tests/run.py whole stock ours 1,2,4,10 $A) > $M/exact-files.txt 2>&1
bash $E/fused/memory/build.sh $T/b/mem stock=$S null=$S ours=$PWD/$T/tree > $W/x2.log 2>&1; rm -rf $T/b/mem/target-* $T/b/mem/tree-* $T/b/mem/crate-*
(cd $M; python3 turned.py ../w/t-new; cd ../w/tool; CARGO_TARGET_DIR=/home/user/mibz2/$T/b/tool cargo build --offline --release -j 3 -q; cp ../../b/tool/release/tool ../bin/tool; rm -rf ../../b/tool) >> $W/x2.log 2>&1
bash $M/mem1.sh > $M/mem1.txt 2>&1; echo mem1 >> $W/x2.log
$W/bin/tool files pool 1 $A $O > $W/pool-1.txt 2>&1
BOTH=1 $W/bin/tool files pool 1 $A $O > $W/pool-1-both.txt 2>&1; echo pool >> $W/x2.log
{ (cd $T/a-memory/rule; for w in 2 4 10; do ../../w/bin/tool sched $w 1 40 *.bz2; done); (cd $T/b/orders/files; for w in 2 4 10; do ../../../w/bin/tool sched $w 1 60 order-[1-6]-{3,17,29,41,58,77,92,101,119}.bz2; done)
  (cd $F; ../../w/bin/tool sched 2 1 60 *.bz2; ../../w/bin/tool sched 4 1 20 *.bz2; ../../w/bin/tool sched 10 1 8 *.bz2); } > $M/sched.txt 2>&1; echo sched >> $W/x2.log
for w in 2 4 10; do bash $M/memn.sh $w 0 $A $O > $M/memn-$w-0.txt 2>&1; echo memn $w 0 >> $W/x2.log; done
for w in 2 4; do bash $M/memn.sh $w 4 $A > $M/memn-$w-4.txt 2>&1; echo memn $w 4 >> $W/x2.log; done
echo finished >> $W/x2.log
