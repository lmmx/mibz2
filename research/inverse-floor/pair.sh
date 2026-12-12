#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -Wall -Wextra -Werror -pedantic -mavx2 -mbmi2 -mpopcnt pair.cpp -o "$d/pair"
"$d/pair" ../../corpora/wikidata.bz2 "$d/floor/"{saving,pair}.bin >pair.tsv 2>pair.log
sha256sum "$d/floor/pair.bin" >>pair.log
