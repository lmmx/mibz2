#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -Wall -Wextra -Werror -pedantic -mavx2 -mbmi2 -mpopcnt variable.cpp -o "$d/variable"
"$d/variable" "$d/floor/reorder.bin" variable_all.tsv >variable.tsv 2>variable.log
