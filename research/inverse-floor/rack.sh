#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -fopenmp -Wall -Wextra -Werror -pedantic -mavx2 -mbmi2 -mpopcnt rack.cpp -o "$d/rack"
"$d/rack" "$d/floor/"{phase,bare}.bin >rack.tsv 2>rack.log
