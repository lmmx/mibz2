#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -Wall -Wextra -Werror -pedantic -O3 -mpopcnt -mbmi2 -mavx2 -fopenmp radius.cpp -o "$d/radius"
"$d/radius" "$d/floor/"{densecut,prices}.bin "${1:-3}" >radius.tsv 2>radius.log
