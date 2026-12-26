#!/bin/sh
# Short-context Body A replay on x1 HELD and distinct HELD, then front-fused I1/I3 on x1 HELD (one process).
cd /home/user/mibz2/research/uc-intermediate/waves/W2/w1-held-verify
python3 scripts/replay_census_held.py x1 1 > out/replay-x1-held.jsonl
python3 scripts/replay_census_held.py distinct 1 > out/replay-distinct-held.jsonl
python3 scripts/cfinal_split.py all 1 > out/cfinal-x1-held.jsonl
python3 scripts/thinq_split.py all 1 > out/thinq-x1-held.jsonl
echo rest4-done
