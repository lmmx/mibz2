#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
./local.sh singleline
"$d/singleline" ../../corpora/wikidata.bz2 /tmp/wiki.raw "$d/floor/room.bin" >singleline.log
