#!/bin/bash
# the comparison with shipped, all of it
cd /home/user/mibz2; export JOIN_BUILD=$PWD/target/cfe-text/b/join
R=target/cfe-wt4/research/explorations/compressed-front-end/join/tests/run.py
echo "== files ($(wc -l < target/cfe-text/m/files.txt))"; python3 $R whole stock ours 1,2,4,10 $(cat target/cfe-text/m/files.txt)
echo "== orders"; python3 $R whole stock ours 1,2,4,10 target/cfe-text/b/orders/files/*.bz2
for s in 811 812 813; do echo "== damage $s"; python3 $R damage stock ours $s 0 1000; done
echo "== mixed"; python3 $R mixed stock > $JOIN_BUILD/m1; python3 $R mixed ours > $JOIN_BUILD/m2; cmp $JOIN_BUILD/m1 $JOIN_BUILD/m2 && echo same
echo "ended"
