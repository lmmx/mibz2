#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -Wall -Wextra -Werror -pedantic -mavx2 -mbmi2 -mpopcnt rootline.cpp -o "$d/rootline"
"$d/rootline" ../../corpora/wikidata.bz2 "$d/floor/"{rootline1,rootline2}.bin >rootline.tsv 2>rootline.log
sha256sum "$d/floor/"rootline{1,2}.bin >>rootline.log
