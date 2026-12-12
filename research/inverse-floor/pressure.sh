#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -Wall -Wextra -Werror -pedantic -mavx2 -mbmi2 -mpopcnt pressure.cpp -o "$d/pressure"
"$d/pressure" "$d/floor/"{phase,masks}.bin pressure_lines.tsv >pressure.tsv
