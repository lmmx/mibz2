#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -Wall -Wextra -Werror -pedantic -mavx2 -mbmi2 -mpopcnt powers.cpp -o "$d/powers"
"$d/powers" "$d/floor/reorder.bin" >powers.tsv 2>powers.log
