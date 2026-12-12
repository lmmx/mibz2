#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -Wall -Wextra -Werror -pedantic -mavx2 -mbmi2 -mpopcnt signature.cpp -o "$d/signature"
"$d/signature" "$d/floor/reorder.bin" >signature.tsv 2>signature.log
