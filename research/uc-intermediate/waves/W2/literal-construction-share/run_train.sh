#!/bin/sh
# Full TRAIN run (x1 ord < 117), checks C1-C5 on every block; two processes.
cd "$(dirname "$0")"
python3 -c "import sys; sys.path.insert(0,'../../../tools'); import blocks as B; print(' '.join(map(str,B.split('x1')[0])))" > out/train_ids.txt
ids=$(cat out/train_ids.txt)
set -- $ids
half=$(( $# / 2 ))
a=$(echo $ids | cut -d' ' -f1-$half); b=$(echo $ids | cut -d' ' -f$((half+1))-)
python3 lit_replay.py x1 $a > out/lit-x1-train.a.jsonl &
python3 lit_replay.py x1 $b > out/lit-x1-train.b.jsonl
wait
cat out/lit-x1-train.a.jsonl out/lit-x1-train.b.jsonl > out/lit-x1-train.jsonl && rm out/lit-x1-train.a.jsonl out/lit-x1-train.b.jsonl
wc -l out/lit-x1-train.jsonl
