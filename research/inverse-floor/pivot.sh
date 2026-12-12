#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
mkdir -p "$d/floor"
g++ -std=c++20 -O3 -Wall -Wextra -pedantic pivot.cpp -o "$d/pivot"
"$d/pivot" ../../corpora/wikidata.bz2 ports.tsv guided.tsv "$d/floor/pivot.bz2" circuits.tsv >pivot.tsv
sha256sum "$d/floor/pivot.bz2"
./witnesses.sh pivot
