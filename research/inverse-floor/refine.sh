#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -Wall -Wextra -Werror -pedantic -mavx2 -mbmi2 -mpopcnt refine.cpp -o "$d/refine"
"$d/refine" "$d/floor/reorder.bin" >refine.tsv 2>refine.log
