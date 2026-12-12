#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
./local.sh sealread
d=../../target
"$d/sealread-test" > sealread.log
"$d/sealread" ../../corpora/wikidata.bz2 "${1:-/tmp/wiki.raw}" 7 "$d"/floor/{sealed,counts}.bin >sealread.tsv 2>>sealread.log
