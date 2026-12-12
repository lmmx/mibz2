#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -Wall -Wextra -Werror -pedantic -O3 -mpopcnt -mbmi2 -mavx2 -fopenmp pathpick.cpp -o "$d/pathpick"
"$d/pathpick" "$d/floor/"{densecut,prices}.bin "${1:-3}" >pathpick.tsv 2>pathpick.log
