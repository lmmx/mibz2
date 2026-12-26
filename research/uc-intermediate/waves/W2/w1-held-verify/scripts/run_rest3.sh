#!/bin/sh
# Second slot (sequential, one process): W1 interval-maps inventor scripts on distinct HELD in chunks of <= 15 blocks
# (each invocation well under 15 min; resumes from ids already written), then short-context Body A replay on HELD,
# (the replay and front-fused runs moved to run_rest4.sh)
D=/home/user/mibz2/research/uc-intermediate/waves/W2/w1-held-verify
W1=/home/user/mibz2/research/uc-intermediate/waves/W1/interval-maps
O=$D/out
cd $D
while pgrep -f "spi_build.py distinct" > /dev/null; do sleep 15; done
todo() {  # $1 = output jsonl; prints remaining distinct HELD ids
  python3 - "$1" <<'PY'
import json, os, sys
sys.path.insert(0, '/home/user/mibz2/research/uc-intermediate/tools'); import blocks as B
done = {json.loads(l)['id'] for l in open(sys.argv[1])} if os.path.exists(sys.argv[1]) else set()
print(' '.join(str(i) for i in B.split('distinct')[1] if i not in done))
PY
}
for job in "spi|comma|," "spi|colon|:" "fwd|comma|," "fwd|colon|:" "fwd|commacolon|,:"; do
  kind=${job%%|*}; rest=${job#*|}; tag=${rest%%|*}; sep=${rest#*|}
  f=$O/$kind-distinct-held-$tag.jsonl
  while :; do
    ids=$(todo $f | tr ' ' '\n' | head -15 | tr '\n' ' ')
    [ -z "$(echo $ids | tr -d ' ')" ] && break
    (cd $W1 && python3 ${kind}_build.py distinct "$sep" $ids) >> $f
  done
done
wc -l $O/*-distinct-held-*.jsonl
echo rest-done
