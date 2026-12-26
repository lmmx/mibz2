#!/bin/sh
# Witness: distinct DEV blocks (ord % 50 == 0, 60 blocks) -> q2_dev.jsonl, q3_dev.jsonl;
# aggregate: python3 agg_q2.py q2_dev.jsonl; python3 agg_q3.py q3_dev.jsonl
cd "$(dirname "$0")" && ./par.sh q2.py dev_ids.txt distinct q2_dev.jsonl && ./par.sh q3.py dev_ids.txt distinct q3_dev.jsonl
