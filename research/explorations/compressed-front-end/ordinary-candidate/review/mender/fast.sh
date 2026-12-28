#!/bin/bash
# what does not take long: api, two copies, frame pointers and no optimisation, oldest compiler
cd /home/user/mibz2/target/cfe-text; E=/home/user/mibz2/target/cfe-wt4/research/explorations/compressed-front-end
echo "== api"; rm -rf b/api; bash candidate/tests/api.sh b/api /home/user/mibz2/target/cfe-rc1/stock tree 5 7 $(ls b/join/in/*-[1-4].bz2 b/orders/files/order-1-*.bz2 | head -160)
echo "== two copies"; python3 m/two.py tree b/two $PWD/b/join/in/text-1.bz2 $PWD/b/join/in/binary-1.bz2 $PWD/b/join/in/wiki-2.bz2; rm -rf b/two
echo "== oldest"; O=$E/join/tests/oldest.sh; bash $O $PWD/tree build --lib --release 2>&1 | tail -1;  bash $O $PWD/tree build --lib 2>&1 | tail -1; rm -rf /home/user/mibz2/target/rust180/t-tree
echo ended
