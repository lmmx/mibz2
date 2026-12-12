#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -Wall -Wextra -Werror -pedantic -fopenmp -mavx2 -mbmi2 -mpopcnt align.cpp -o "$d/align"
"$d/align" "$d/floor/phase.bin" "${1:-3}" >align.tsv 2>align.log
python3 align.py >align.txt
"$d/align" "$d/floor/phase.bin" "${1:-3}" align.choice >align_full.tsv 2>align_full.log
python3 align.py full >align_full.txt
