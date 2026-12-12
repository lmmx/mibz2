#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -Wall -Wextra -Werror -pedantic -mavx2 -mbmi2 -mpopcnt just.cpp -o "$d/just"
"$d/just" "$d/floor/reorder.bin" /tmp/wiki.raw >just.tsv 2>just.log
