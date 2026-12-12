#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
./local.sh rootread
"$d/rootread" ../../corpora/wikidata.bz2 /tmp/wiki.raw "$d/floor/"rootline{1,2}.bin >rootread.log
