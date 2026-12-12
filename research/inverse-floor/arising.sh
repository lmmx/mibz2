#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -mpclmul -mavx2 -mbmi2 -Wall -Wextra -Werror -pedantic arising.cpp -o "$d/arising"
"$d/arising" ../../corpora/wikidata.bz2 "$d/floor/"{pivot.bz2,arising.bin} >arising.tsv 2>arising.log
sha256sum "$d/floor/arising.bin" >>arising.log
./local.sh arising_check
"$d/arising_check" "$d/floor/"{joined,arising}.bin >>arising.log
