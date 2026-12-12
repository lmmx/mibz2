#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -Wall -Wextra -Werror -pedantic -mavx2 -mbmi2 -mpopcnt waveset.cpp -o "$d/waveset"
"$d/waveset" ../../corpora/wikidata.bz2 "$d/floor/"{bare,waveset1,waveset2}.bin >waveset.tsv 2>waveset.log
sha256sum "$d/floor/"waveset{1,2}.bin >>waveset.log
