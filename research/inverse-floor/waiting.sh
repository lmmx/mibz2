#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -fopenmp -Wall -Wextra -Werror -pedantic -mavx2 -mbmi2 -mpopcnt waiting.cpp -o "$d/waiting"
"$d/waiting" "$d/floor/reorder.bin" >waiting.tsv 2>waiting.log
