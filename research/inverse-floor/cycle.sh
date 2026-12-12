#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -Wall -Wextra -Werror -pedantic -mavx2 -mbmi2 -mpopcnt cycle.cpp -o "$d/cycle"
"$d/cycle" "$d/floor/reorder.bin" >cycle.tsv 2>cycle.log
