#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
./local.sh sealstage
d=../../target
"$d/sealstage-test" > sealstage.log
"$d/sealstage" ../../corpora/wikidata.bz2 "${1:-/tmp/wiki.raw}" 7 "$d"/floor/{sealed,counts}.bin >sealstage.tsv 2>>sealstage.log
