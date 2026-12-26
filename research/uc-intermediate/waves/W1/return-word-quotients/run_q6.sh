#!/bin/sh
# Witness for body B3 (fused greedy literal pairs): x1 TRAIN (117) and distinct DEV (60), frozen pi.json / s64.json.
cd "$(dirname "$0")"
./par.sh q6.py train_ids.txt x1 q6_train.jsonl
./par.sh q6.py dev_ids.txt distinct q6_dev.jsonl
python3 agg_q6.py q6_train.jsonl q3_train.jsonl > agg_q6.txt
python3 agg_q6.py q6_dev.jsonl q3_dev.jsonl > agg_q6_dev.txt
cat agg_q6.txt agg_q6_dev.txt
