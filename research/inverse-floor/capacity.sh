#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -Wall -Wextra -Werror -pedantic -O3 -mpopcnt -mbmi2 -fopenmp capacity.cpp -o "$d/capacity"
"$d/capacity" "$d/floor/densecut.bin" "${1:-3}" >capacity.tsv 2>capacity.log
