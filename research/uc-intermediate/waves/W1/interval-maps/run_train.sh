#!/bin/sh
# Full TRAIN census (x1 ord < 117), 3 parallel shards; output out/ivm-x1-train.jsonl (one JSON line per block)
cd "$(dirname "$0")"
mkdir -p out
IDS=$(python3 -c "import sys; sys.path.insert(0,'../../../tools'); import blocks as B; print(' '.join(map(str,B.split('x1')[0])))")
echo $IDS | tr ' ' '\n' | awk 'NR%3==1' | xargs python3 ivm.py x1 > out/ivm-x1-train.a.jsonl &
echo $IDS | tr ' ' '\n' | awk 'NR%3==2' | xargs python3 ivm.py x1 > out/ivm-x1-train.b.jsonl &
echo $IDS | tr ' ' '\n' | awk 'NR%3==0' | xargs python3 ivm.py x1 > out/ivm-x1-train.c.jsonl &
wait
cat out/ivm-x1-train.[abc].jsonl | python3 -c "import sys,json; L=[json.loads(l) for l in sys.stdin]; L.sort(key=lambda d:d['id']); [print(json.dumps(d)) for d in L]" > out/ivm-x1-train.jsonl
rm out/ivm-x1-train.[abc].jsonl
wc -l out/ivm-x1-train.jsonl
