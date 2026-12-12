#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -Wall -Wextra -Werror -pedantic -mavx2 -mbmi2 -mpopcnt pair.cpp -o "$d/pair"
for v in 1 2;do
    "$d/pair" ../../corpora/wikidata.bz2 "$d/floor/saving.bin" "$d/floor/walkpair$v.bin" "$v" >"walkpair$v.tsv" 2>"walkpair$v.log"
    sha256sum "$d/floor/walkpair$v.bin" >>"walkpair$v.log"
done
