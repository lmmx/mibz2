#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -Wall -Wextra -Werror -pedantic -O3 -mpopcnt -mbmi2 -mavx2 -fopenmp islands_bound.cpp -o "$d/islands_bound"
"$d/islands_bound" "$d/floor/prices.bin" "${1:-3}" >islands_bound.tsv 2>islands_bound.log
