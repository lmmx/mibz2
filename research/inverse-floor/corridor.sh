#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -Wall -Wextra -Werror -pedantic -O3 -mpopcnt -mbmi2 -fopenmp corridor.cpp -o "$d/corridor"
"$d/corridor" "$d/floor/densecut.bin" together_limits_choices.tsv "${1:-3}" >corridor.tsv 2>corridor.log
