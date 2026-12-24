#!/bin/sh
# R9 f2-lite-in-frame replay (build-free; ~1 min total on one core)
set -e
cd "$(dirname "$0")"
IDS="53 101 137 165 229 263 313 375"
python3 -B census1.py $IDS > census1.jsonl && python3 -B agg1.py census1.jsonl > census1.agg.txt
for mode in text lanes; do for th in 2 4 8 16 32 64; do python3 -B census2.py $mode $th 0 $IDS > c2_${mode}_t${th}.jsonl; done; done
for th in 8 16 32; do PAGE=256 python3 -B census2.py lanes $th 0 $IDS > c2_lanesP_t${th}.jsonl; done
python3 -B agg2.py > census2.agg.txt
python3 -B ceiling.py $IDS > ceiling.jsonl
for th in 8 16; do for D in 1 2 4 15; do python3 -B cable.py $th $D $IDS > cable_t${th}_D${D}.jsonl; done
  LINE=16 python3 -B cable.py $th 15 $IDS > cable_t${th}_D15_line.jsonl
  UPONLY=1 python3 -B cable.py $th 3 $IDS > cable_t${th}_D3_uponly.jsonl; done
python3 -B price.py > price.out
export PATH=$HOME/.elan/bin:$PATH; lean +leanprover/lean4:v4.37.1 CER.lean > lean-check.out 2>&1; echo "exit $?" >> lean-check.out
