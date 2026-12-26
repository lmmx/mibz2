#!/bin/sh
# Witness: all 117 x1 TRAIN blocks -> q3_train.jsonl; aggregate: python3 agg_q3.py
cd "$(dirname "$0")" && ./par.sh q3.py train_ids.txt x1 q3_train.jsonl
