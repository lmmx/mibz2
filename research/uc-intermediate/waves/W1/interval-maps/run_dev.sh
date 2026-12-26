#!/bin/sh
# DEV distinct regime sample (distinct ord % 50 == 0 is the DEV split; first 12 DEV blocks); out/spi-distinct-dev-*.jsonl
cd "$(dirname "$0")"
IDS=$(python3 -c "import sys; sys.path.insert(0,'../../../tools'); import blocks as B; print(' '.join(map(str,B.split('distinct')[0][:12])))")
python3 spi_build.py distinct , $IDS > out/spi-distinct-dev-comma.jsonl &
python3 spi_build.py distinct : $IDS > out/spi-distinct-dev-colon.jsonl &
python3 -c "
import sys, json; sys.path.insert(0,'../../../tools'); import blocks as B
for i in map(int, sys.argv[1:]):
    b = B.load(i, 'distinct'); print(json.dumps(dict(id=i, n=b.n, m=int(b.open_retained(16).sum()), r=len(b.runs()[0]))))
" $IDS > out/open-distinct-dev.jsonl &
wait
