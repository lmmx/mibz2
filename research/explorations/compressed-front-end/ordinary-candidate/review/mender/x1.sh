#!/bin/bash
# the inputs, both programs of the comparison, the suites and the exactness of the frozen tree
cd /home/user/mibz2; T=target/cfe-text; M=$T/m; E=target/cfe-wt4/research/explorations/compressed-front-end; export JOIN_BUILD=$PWD/$T/b/join; R="python3 $E/join/tests/run.py"
renice -n 10 $$ > /dev/null; export PYTHONDONTWRITEBYTECODE=1
python3 -c "import sys, pathlib; sys.path.insert(0, \"$E/join/tests\"); import run; run.ROOT = pathlib.Path.cwd(); run.inputs()" > $T/w/x1.log 2>&1
$R build stock $PWD/target/cfe-rc1/stock >> $T/w/x1.log 2>&1; rm -rf $T/b/join/compare
(cd $T/candidate/tests/orders; CARGO_TARGET_DIR=/home/user/mibz2/$T/b/orders/t cargo build --release --offline -q -j 3; cp /home/user/mibz2/$T/b/orders/t/release/orders /home/user/mibz2/$T/b/orders/orders) >> $T/w/x1.log 2>&1; rm -rf $T/b/orders/t
mkdir -p $T/b/orders/files; for s in 1 2 3 4 5 6; do $T/b/orders/orders $T/b/orders/files $s 125; done >> $T/w/x1.log 2>&1
echo "inputs $(ls $T/b/join/in | wc -l), orders $(ls $T/b/orders/files | wc -l)" >> $T/w/x1.log
bash $M/final1.sh >> $T/w/x1.log 2>&1
echo finished >> $T/w/x1.log
