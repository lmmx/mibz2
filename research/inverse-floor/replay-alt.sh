#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
mkdir -p "$d/floor"
g++ -std=c++20 -O3 -Wall -Wextra -pedantic replay-alt.cpp -o "$d/replay-alt"
"$d/replay-alt" ../../corpora/wikidata.bz2 alternatives.tsv "$d/floor/alternatives.bz2" >"$d/floor/reordering.tsv"
echo '36b906f22da1eb63722d65b34c20126907a56d0bf548b7ea499bb89b7d7b7b19  ../../target/floor/alternatives.bz2'|sha256sum -c -
./witnesses.sh alternatives
python3 -B alternatives.py|cmp - alternatives-summary.txt
