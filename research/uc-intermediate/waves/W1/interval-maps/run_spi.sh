#!/bin/sh
# Exact run-only constructor over TRAIN (x1 ord < 117) for several separator classes; out/spi-x1-train-<tag>.jsonl
cd "$(dirname "$0")"
mkdir -p out
IDS=$(python3 -c "import sys; sys.path.insert(0,'../../../tools'); import blocks as B; print(' '.join(map(str,B.split('x1')[0])))")
for pair in "comma|," "colon|:" "commacolon|,:" "quote|\"" "punct|,:{}[]"; do
  tag=${pair%%|*}; sep=${pair#*|}
  ( echo $IDS | tr ' ' '\n' | xargs python3 spi_build.py x1 "$sep" > out/spi-x1-train-$tag.jsonl ) &
done
wait
wc -l out/spi-x1-train-*.jsonl
