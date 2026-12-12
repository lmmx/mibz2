#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -Wall -Wextra -Werror -pedantic -mpopcnt -mbmi2 roundcheck.cpp -o "$d/roundcheck"
"$d/roundcheck" ../../corpora/wikidata.bz2 "$d"/floor/{sandwich,rounded}.bin >roundcheck.tsv 2>roundcheck.log
