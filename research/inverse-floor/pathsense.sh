#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -Wall -Wextra -Werror -pedantic -mavx2 -mbmi2 -mpopcnt pathsense.cpp -o "$d/pathsense"
"$d/pathsense" "$d/floor/reorder.bin" >pathsense.tsv 2>pathsense.log
