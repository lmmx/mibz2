#!/bin/sh
# twin_check (W2 copy, train-only assert lifted) over all 116 x1 HELD blocks, in 4 sequential chunks (< 15 min each).
D=/home/user/mibz2/research/uc-intermediate/waves/W2/w1-held-verify
cd $D
python3 -c "import sys; sys.path.insert(0,'/home/user/mibz2/research/uc-intermediate/tools'); import blocks as B; h=B.split('x1')[1]; [print(' '.join(map(str,h[k::4]))) for k in range(4)]" > out/twin_chunks.txt
: > out/twin-x1-held.jsonl
while read ids; do
  python3 scripts/twin_check_held.py $ids >> out/twin-x1-held.jsonl
done < out/twin_chunks.txt
wc -l out/twin-x1-held.jsonl
