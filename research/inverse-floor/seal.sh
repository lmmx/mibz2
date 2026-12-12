#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -Wall -Wextra -pedantic -Werror -mpopcnt -mbmi2 seal.cpp -o "$d/seal"
"$d/seal" ../../corpora/wikidata.bz2 "$d"/floor/{sealed,counts}.bin >seal.tsv 2>seal.log
sha256sum "$d"/floor/{sealed,counts}.bin >>seal.log
cmp "$d"/floor/{sealed,joinwords}.bin
