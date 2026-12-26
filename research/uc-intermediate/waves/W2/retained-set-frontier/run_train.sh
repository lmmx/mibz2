#!/bin/sh
# Full TRAIN census of the frontier families (fams-train.txt), 4 chunks, 2 processes at a time (~8 min a chunk on a
# loaded 4-core VM). Output out/train-c{0..3}.jsonl
cd "$(dirname "$0")"
chunk() { python3 -c "print(' '.join(str(i) for i in range($1,117,4)))"; }
python3 frontier.py x1 @fams-train.txt $(chunk 0) > out/train-c0.jsonl &
python3 frontier.py x1 @fams-train.txt $(chunk 1) > out/train-c1.jsonl &
wait
python3 frontier.py x1 @fams-train.txt $(chunk 2) > out/train-c2.jsonl &
python3 frontier.py x1 @fams-train.txt $(chunk 3) > out/train-c3.jsonl &
wait
