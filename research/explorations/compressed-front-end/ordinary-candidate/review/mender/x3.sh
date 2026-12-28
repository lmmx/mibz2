#!/bin/bash
# the rest, each step once: what w/x3.log names is done
renice -n 10 $$ > /dev/null; export PYTHONDONTWRITEBYTECODE=1
cd /home/user/mibz2; T=$PWD/target/cfe-text; M=$T/m; W=$T/w; E=$PWD/target/cfe-wt4/research/explorations/compressed-front-end; export JOIN=$E/join JOIN_BUILD=$T/b/join
step() { grep -qx "$1" $W/x3.log 2>/dev/null && return; cd /home/user/mibz2; "$1"; cd /home/user/mibz2; echo "$1" >> $W/x3.log; }
dwhole() { rm -rf $T/b/before; cp -r $T/tree $T/b/before; rm -rf $T/b/before/src; cp -r $W/src-before $T/b/before/src; bash $E/fused/memory/build.sh $T/b/mem before=$T/b/before > $W/x3-build.txt 2>&1; rm -rf $T/b/before $T/b/mem/target-* $T/b/mem/tree-* $T/b/mem/crate-*
  python3 $M/dwhole.py 1 100 $T/b/orders/files/order-5-79.bz2 $T/b/orders/files/order-4-121.bz2 > $W/dwhole.txt 2>&1; }
price() { CS=cargo bash $W/price.sh; cp $W/price-cargo.txt $M/price-new-cargo.txt; }
reviewers() { export BIN=$T/b/mem/bin; B=$T/b-memory/files
  { for s in 0 4; do SHOW=20 python3 $E/fused/memory/split.py ours 2 31 $s $B/{list-two,list-two-b,list-two-c,seg-two,seg-two-5,d6,first}.bz2; SHOW=20 python3 $E/fused/memory/split.py ours 4 31 $s $B/{list-four,list-four-b,seg-four}.bz2; SHOW=20 python3 $E/fused/memory/split.py ours 10 31 $s $B/{list-ten,list-ten-b}.bz2; done; } > $W/reviewers-pool.txt 2>&1
  bash $W/pipe.sh > $W/pipe.txt 2>&1; for i in 1 2 3; do python3 $W/each.py par 2 31 $B/refused-par.bz2; done >> $W/pipe.txt 2>&1; }
fast() { bash $M/fast.sh > $M/fast.log 2>&1; rm -rf $T/b/api $T/b/two; }
held() { bash $T/candidate/tests/shipped_held.sh $T/tree $T/b/held > $M/held.txt 2>&1; rm -rf $T/b/held; }
vg() { sed -n '/^( for f in/,/memcheck.txt/p' $M/final5.sh > $W/vg.sh; (T=target/cfe-text; M=$T/m; . $W/vg.sh); }
own() { cd $T/a-memory/rule; X=$W/bin/tool; { export OWN=1 WARM=10; $X clock 2 5 two-*.bz2 refused-two.bz2 wait-*.bz2; $X clock 4 3 four-*.bz2 refused-four.bz2; $X clock 10 3 eight-*.bz2 refused-eight.bz2; $X clock 2 5 $T/b-memory/files/{list-two,list-two-b,list-two-c,seg-two,seg-two-5,d6,first}.bz2; $X clock 4 3 $T/b-memory/files/{list-four,list-four-b,seg-four}.bz2; unset OWN
  for s in 1 2 3; do $X hunt 2 $s 60 2; done; for s in 1 2; do $X hunt 4 $s 40 2; done; $X hunt 10 1 15 2; } > $M/own.txt 2>&1; }
routes() { F="$(cat $M/files.txt)"; G="$(ls $F | xargs stat -c '%s %n' | awk '$1 < 6000000 {print $2}')"
  for w in 2 4 10; do python3 $W/routes.py preader $w 3 $G > $W/routes-preader-$w.txt 2>&1; done; for w in 2 4; do python3 $W/routes.py par $w 3 $G > $W/routes-par-$w.txt 2>&1; done; }
faults() { python3 $T/candidate/tests/faults.py $T/tree $T/b/faults > $M/faults-all.txt 2>&1; rm -rf $T/b/faults; }
for s in dwhole price reviewers fast held vg own routes faults; do step $s; done
echo finished >> $W/x3.log
