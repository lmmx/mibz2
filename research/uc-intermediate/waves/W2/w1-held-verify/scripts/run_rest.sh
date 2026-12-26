#!/bin/sh
# Second slot after the x1 interval-maps chain: distinct HELD interval-maps scripts, short-context Body A replay
# on HELD, front-fused I1/I3 on HELD, compressed-permutations identity on HELD (all one process).
D=/home/user/mibz2/research/uc-intermediate/waves/W2/w1-held-verify
cd $D
while pgrep -f "run_im_held.sh x1" > /dev/null; do sleep 20; done
sh scripts/run_im_held.sh distinct > out/run_im_held_distinct.log 2>&1
python3 scripts/replay_census_held.py x1 1 > out/replay-x1-held.jsonl
python3 scripts/replay_census_held.py distinct 1 > out/replay-distinct-held.jsonl
python3 scripts/cfinal_split.py all 1 > out/cfinal-x1-held.jsonl
python3 scripts/thinq_split.py all 1 > out/thinq-x1-held.jsonl
echo rest-done
