#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -O3 -std=c++20 -Wall -Wextra -Werror -pedantic -mbmi2 -mpopcnt densecut.cpp -o "$d/densecut"
"$d/densecut" ../../corpora/wikidata.bz2 "$d/floor/densecut.bin" >densecut.tsv 2>densecut.log
sha256sum "$d/floor/densecut.bin" >>densecut.log
