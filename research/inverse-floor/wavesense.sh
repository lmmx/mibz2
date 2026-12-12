#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
./local.sh pairread
for v in 1 2;do
    "$d/pairread" ../../corpora/wikidata.bz2 /tmp/wiki.raw "$d/floor/waveset$v.bin" 1 "$v" >"wavesense$v.log"
done
cmp wavesense1.log wavesense2.log
