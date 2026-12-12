#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
./local.sh pairread
for v in 1 2; do
    "$d/pairread" ../../corpora/wikidata.bz2 /tmp/wiki.raw "$d/floor/walkpair$v.bin" "$v" >"walkread$v.log"
    cmp "walkread$v.log" pairread.log
done
