#!/bin/bash
# all checks of the frozen tree, each step once: what w/x4.log names is done
renice -n 10 $$ > /dev/null; export PYTHONDONTWRITEBYTECODE=1
cd /home/user/mibz2; T=$PWD/target/cfe-text; M=$T/m; W=$T/w; E=$PWD/target/cfe-wt4/research/explorations/compressed-front-end; export JOIN=$E/join JOIN_BUILD=$T/b/join; B=$T/b-memory/files
A="$(cat $M/files.txt)"; O="$(cd /home/user/mibz2; ls target/cfe-text/b/orders/files/*.bz2)"
step() { grep -qx "$1" $W/x4.log 2>/dev/null && return; cd /home/user/mibz2; "$1"; cd /home/user/mibz2; echo "$1" >> $W/x4.log; }
exact() { bash $M/final1.sh; }
mem1() { bash $E/fused/memory/build.sh $T/b/mem ours=$T/tree > $W/x4-build.txt 2>&1; rm -rf $T/b/mem/target-* $T/b/mem/tree-* $T/b/mem/crate-*; bash $M/mem1.sh > $M/mem1.txt 2>&1
  $W/bin/tool files pool 1 $A $O > $W/pool-1.txt 2>&1; BOTH=1 $W/bin/tool files pool 1 $A $O > $W/pool-1-both.txt 2>&1; }
pipe() { bash $W/pipe.sh > $W/pipe.txt 2>&1; for i in 1 2 3 4; do python3 $W/each.py par 2 31 $B/refused-par.bz2; done >> $W/pipe.txt 2>&1
  G="$(ls $A | xargs stat -c '%s %n' | awk '$1 >= 6000000 {print $2}')"; for w in 2 4 10; do python3 $W/routes.py preader $w 3 $G; python3 $W/routes.py par $w 3 $G; done > $W/routes-large.txt 2>&1; }
fast() { bash $M/fast.sh > $M/fast.log 2>&1; rm -rf $T/b/api $T/b/two; }
held() { bash $T/candidate/tests/shipped_held.sh $T/tree $T/b/held > $M/held.txt 2>&1; rm -rf $T/b/held; }
vg() { sed -n '/^( for f in/,/memcheck.txt/p' $M/final5.sh > $W/vg.sh; (T=target/cfe-text; M=$T/m; . $W/vg.sh); }
faults() { python3 $T/candidate/tests/faults.py $T/tree $T/b/faults > $M/faults-all.txt 2>&1; rm -rf $T/b/faults; }
for s in exact mem1 pipe fast held vg faults; do step $s; done
echo finished >> $W/x4.log
