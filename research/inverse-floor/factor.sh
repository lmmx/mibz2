#!/bin/bash
set -eu
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -Wall -Wextra -Werror -pedantic -mavx2 -mbmi2 -mpopcnt factor.cpp -o "$d/factor"
"$d/factor" "$d/floor/room.bin" >factor.tsv 2>factor.log
