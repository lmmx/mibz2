#!/bin/sh
# Forward exact constructor (P8-type control) over TRAIN for three classes; out/fwd-x1-train-<tag>.jsonl
cd "$(dirname "$0")"
IDS=$(python3 -c "import sys; sys.path.insert(0,'../../../tools'); import blocks as B; print(' '.join(map(str,B.split('x1')[0])))")
for pair in "comma|," "colon|:" "commacolon|,:"; do
  tag=${pair%%|*}; sep=${pair#*|}
  ( echo $IDS | tr ' ' '\n' | xargs python3 fwd_build.py x1 "$sep" > out/fwd-x1-train-$tag.jsonl ) &
done
wait
wc -l out/fwd-x1-train-*.jsonl
