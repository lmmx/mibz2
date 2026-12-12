#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -O3 -std=c++20 -Wall -Wextra -Werror -pedantic -mbmi2 -mpopcnt trace.cpp -o "$d/trace"
"$d/trace" ../../corpora/wikidata.bz2 "$d/floor/chains.bin" >trace.tsv 2>trace.log
sha256sum "$d/floor/chains.bin" >>trace.log
