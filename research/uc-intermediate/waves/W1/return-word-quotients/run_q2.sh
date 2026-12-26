#!/bin/sh
# Witness: all 117 x1 TRAIN blocks (ord < 117) -> q2_train.jsonl (one JSON line per block); aggregate: python3 agg_q2.py
cd "$(dirname "$0")" && ./par.sh q2.py train_ids.txt x1 q2_train.jsonl
