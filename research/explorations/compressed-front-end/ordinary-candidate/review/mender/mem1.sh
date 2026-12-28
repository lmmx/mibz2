#!/bin/bash
# one worker: the attempt's peak and the whole decode's over all files and the made orders
cd /home/user/mibz2; export BIN=$PWD/target/cfe-text/b/mem/bin; F=target/cfe-wt4/research/explorations/compressed-front-end/fused/memory
echo "== attempt, files"; OVER=target/cfe-text/m/over1 python3 $F/split.py ours 1 3 0 $(cat target/cfe-text/m/files.txt)
echo "== attempt, orders"; python3 $F/split.py ours 1 3 0 target/cfe-text/b/orders/files/*.bz2
echo "== whole decode, files"; python3 $F/peaks.py ours 1 3 0 $(cat target/cfe-text/m/files.txt)
echo "== whole decode, orders"; python3 $F/peaks.py ours 1 3 0 target/cfe-text/b/orders/files/*.bz2
echo ended
