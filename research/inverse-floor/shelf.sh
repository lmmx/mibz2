#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -fopenmp -Wall -Wextra -Werror -pedantic -mavx2 -mbmi2 -mpopcnt shelf.cpp -o "$d/shelf"
"$d/shelf" "$d/floor/"{phase,bare}.bin >shelf.tsv 2>shelf.log
