#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
flags=(-std=c++20 -O3 -mpclmul -mavx2 -Werror -Wall -Wextra -pedantic)
g++ "${flags[@]}" observe_test.cpp -o "$d/observe-test"
"$d/observe-test" >observe_test.log
g++ "${flags[@]}" observe.cpp -o "$d/observe"
"$d/observe" ../../corpora/wikidata.bz2 "$d/floor/pivot.bz2" "${1:-9}" >observe.tsv 2>observe.log
