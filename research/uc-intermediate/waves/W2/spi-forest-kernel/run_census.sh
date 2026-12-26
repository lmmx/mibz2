#!/bin/sh
# Full TRAIN (x1 ord < 117) and DEV distinct (ord % 50 == 0) census for sep ','  (2 processes)
cd "$(dirname "$0")"
python3 census.py x1 , $(seq 0 2 116) > out/census-x1-train-comma.a.jsonl &
python3 census.py x1 , $(seq 1 2 116) > out/census-x1-train-comma.b.jsonl &
wait
cat out/census-x1-train-comma.a.jsonl out/census-x1-train-comma.b.jsonl > out/census-x1-train-comma.jsonl
rm out/census-x1-train-comma.a.jsonl out/census-x1-train-comma.b.jsonl
python3 -c "import sys; sys.path.insert(0,'../../../tools'); import blocks as B; print(' '.join(map(str,B.split('distinct')[0])))" > out/dev.ids
python3 census.py distinct , $(cat out/dev.ids) > out/census-distinct-dev-comma.jsonl
