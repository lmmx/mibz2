#!/bin/sh
# Reproduce W1 interval-maps per-block outputs on a 13-block TRAIN sample with the inventor's unchanged scripts,
# then compare line-for-line against the W1 jsonl files. Usage: sh repro_im_train.sh
W1=/home/user/mibz2/research/uc-intermediate/waves/W1/interval-maps
O=/home/user/mibz2/research/uc-intermediate/waves/W2/w1-held-verify/repro
IDS="0 10 20 30 40 50 60 70 80 90 100 110 116"
cd "$W1"
python3 ivm.py x1 $IDS > $O/ivm-train13.jsonl
for pair in "comma|," "colon|:" "commacolon|,:" "quote|\"" "punct|,:{}[]"; do
  tag=${pair%%|*}; sep=${pair#*|}
  python3 spi_build.py x1 "$sep" $IDS > $O/spi-train13-$tag.jsonl
done
for pair in "comma|," "colon|:" "commacolon|,:"; do
  tag=${pair%%|*}; sep=${pair#*|}
  python3 fwd_build.py x1 "$sep" $IDS > $O/fwd-train13-$tag.jsonl
done
python3 - <<PY
import json
O='$O'; W='$W1/out/'
def cmp(mine, theirs):
    T={json.loads(l)['id']:json.loads(l) for l in open(W+theirs)}
    M=[json.loads(l) for l in open(O+'/'+mine)]
    eq=sum(T[d['id']]==d for d in M)
    print(f'{mine}: {eq}/{len(M)} lines identical to W1 {theirs}')
cmp('ivm-train13.jsonl','ivm-x1-train.jsonl')
for t in ['comma','colon','commacolon','quote','punct']: cmp(f'spi-train13-{t}.jsonl', f'spi-x1-train-{t}.jsonl')
for t in ['comma','colon','commacolon']: cmp(f'fwd-train13-{t}.jsonl', f'fwd-x1-train-{t}.jsonl')
PY
