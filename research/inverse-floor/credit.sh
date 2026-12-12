#!/bin/bash
set -eu
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -Wall -Wextra -Werror -pedantic -mavx2 -mbmi2 -mpopcnt credit.cpp -o "$d/credit"
"$d/credit" "$d/floor/room.bin" >credit.tsv
