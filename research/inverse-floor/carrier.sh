#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -Wall -Wextra -Werror -pedantic -mavx2 -mbmi2 -mpopcnt carrier.cpp -o "$d/carrier"
"$d/carrier" ../../corpora/wikidata.bz2 "$d/floor/"{phase,masks,carrier}.bin >carrier.tsv 2>carrier.log
sha256sum "$d/floor/carrier.bin" >>carrier.log
