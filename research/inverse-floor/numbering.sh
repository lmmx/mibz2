#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -Wall -Wextra -Werror -pedantic -mavx2 -mbmi2 -mpopcnt numbering.cpp -o "$d/numbering"
"$d/numbering" "$d/floor/reorder.bin" >numbering.tsv 2>numbering.log
