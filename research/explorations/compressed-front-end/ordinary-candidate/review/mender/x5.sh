#!/bin/bash
# all checks of the frozen tree, each step once: what w/x5.log names is done (memory of the pool at one worker and at several was measured before: only read.rs and tests changed since)
renice -n 10 $$ > /dev/null; export PYTHONDONTWRITEBYTECODE=1
cd /home/user/mibz2; T=$PWD/target/cfe-text; M=$T/m; W=$T/w; E=$PWD/target/cfe-wt4/research/explorations/compressed-front-end; export JOIN=$E/join JOIN_BUILD=$T/b/join; B=$T/b-memory/files
A="$(cat $M/files.txt)"
step() { grep -qx "$1" $W/x5.log 2>/dev/null && return; cd /home/user/mibz2; "$1"; cd /home/user/mibz2; echo "$1" >> $W/x5.log; }
exact() { bash $M/final1.sh; }
routes() { bash $W/retool.sh; bash $W/pipe.sh > $W/pipe.txt 2>&1; for i in 1 2 3 4; do python3 $W/each.py par 2 31 $B/refused-par.bz2; done >> $W/pipe.txt 2>&1
  for r in "preader 2" "preader 4" "preader 10" "par 2" "par 4" "par 10"; do set -- $r; python3 $W/routes.py $1 $2 3 $A > $W/routes-$1-$2.txt 2>&1; done; }
fast() { bash $M/fast.sh > $M/fast.log 2>&1; rm -rf $T/b/api $T/b/two; }
held() { bash $T/candidate/tests/shipped_held.sh $T/tree $T/b/held > $M/held.txt 2>&1; rm -rf $T/b/held; }
vg() { sed -n '/^( for f in/,/memcheck.txt/p' $M/final5.sh > $W/vg.sh; (T=target/cfe-text; M=$T/m; . $W/vg.sh); }
for s in exact routes fast held vg; do step $s; done
echo finished >> $W/x5.log
