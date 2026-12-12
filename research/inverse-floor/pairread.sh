#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
./local.sh pairread
"$d/pairread" ../../corpora/wikidata.bz2 /tmp/wiki.raw "$d/floor/pair.bin" >pairread.log
