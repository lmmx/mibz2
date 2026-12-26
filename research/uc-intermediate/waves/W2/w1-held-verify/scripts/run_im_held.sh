#!/bin/sh
# W1 interval-maps inventor scripts, unchanged, on a HELD split. usage: sh run_im_held.sh x1|distinct
# x1: ivm + spi (5 classes) + fwd (3 classes) over all 116 x1 HELD blocks.
# distinct: spi (',' and ':', as W1's DEV sample) + fwd (3 classes) over all 59 distinct HELD blocks.
S=$1
W1=/home/user/mibz2/research/uc-intermediate/waves/W1/interval-maps
O=/home/user/mibz2/research/uc-intermediate/waves/W2/w1-held-verify/out
IDS=$(python3 -c "import sys; sys.path.insert(0,'/home/user/mibz2/research/uc-intermediate/tools'); import blocks as B; print(' '.join(map(str,B.split('$S')[1])))")
cd "$W1"
if [ "$S" = x1 ]; then python3 ivm.py $S $IDS > $O/ivm-$S-held.jsonl; fi   # distinct: the independent census covers I1-I6
for pair in "comma|," "colon|:" "commacolon|,:" "quote|\"" "punct|,:{}[]"; do
  tag=${pair%%|*}; sep=${pair#*|}
  if [ "$S" = distinct ] && [ "$tag" != comma ] && [ "$tag" != colon ]; then continue; fi
  python3 spi_build.py $S "$sep" $IDS > $O/spi-$S-held-$tag.jsonl
done
for pair in "comma|," "colon|:" "commacolon|,:"; do
  tag=${pair%%|*}; sep=${pair#*|}
  python3 fwd_build.py $S "$sep" $IDS > $O/fwd-$S-held-$tag.jsonl
done
wc -l $O/*-$S-held*.jsonl
