#!/bin/bash
# further measurements of memory: the same orders of turns; resident memory of small plain files; made files 126 to 150 of five seeds
cd /home/user/mibz2/target/cfe-text; M=$PWD/m
( cd a-memory/rule; for w in 2 4 10; do $M/tool-new sched $w 1 40 *.bz2 | cut -c1-260; done; cd $M/../b/orders/files; for w in 2 4 10; do $M/tool-new sched $w 1 60 order-[1-6]-{3,17,29,41,58,77,92,101,119}.bz2 | cut -c1-260; done ) > $M/sched.txt 2>&1
( mkdir -p b/rss/small; cd b/rss; python3 $M/../a-memory/mksmall.py; sed 's#^T=.*#T="'$M'/tool-new"; route,w,runs,files=sys.argv[1],sys.argv[2],int(sys.argv[3]),sys.argv[4:]#' $M/../a-memory/rss.py > rss.py; sed 's#tool-new#tool-old#' rss.py > rss-old.py
  for p in rss-old.py rss.py; do echo "== $p"; for r in pool reader; do python3 $p $r 1 5 small/*.bz2; done; SHOW=9 python3 $p pool 1 15 small/{rustc-80000-l1,cargo-64000-l9,rustc-joined-45000}.bz2; SHOW=9 python3 $p reader 1 15 small/{rustc-80000-l1,cargo-64000-l9,rustc-joined-45000}.bz2; python3 $p pool 10 7 small/*-l1.bz2; done ) > $M/rss.txt 2>&1; rm -rf b/rss
( cd candidate/tests/orders; CARGO_TARGET_DIR=$M/../b/ordersbin cargo build --offline --release -q -j 2; cd $M/..; for s in 1 2 3 4 5; do mkdir -p b/orders2/$s; b/ordersbin/release/orders b/orders2/$s $s 150 > /dev/null; done; rm -rf b/ordersbin
  F=$(for s in 1 2 3 4 5; do for i in $(seq 125 149); do echo target/cfe-text/b/orders2/$s/order-$s-$i.bz2; done; done); ls -d $(cd /home/user/mibz2; ls $F 2>/dev/null | head -1 | sed 's#^#/home/user/mibz2/#'); for w in 2 4 10; do bash $M/memn.sh $w 0 $F; done ) > $M/orders2.txt 2>&1
rm -rf b/orders2 candidate/tests/orders/target
echo done
