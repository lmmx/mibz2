#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
flags=(-std=c++20 -O3 -mpopcnt -mbmi2 -pedantic -Wall -Wextra -Werror)
g++ "${flags[@]}" intervals_test.cpp -o "$d/intervals-test"
"$d/intervals-test" >intervals_test.log
g++ "${flags[@]}" intervals.cpp -o "$d/intervals"
"$d/intervals" "$d/floor/chains.bin" interval_blocks.tsv >intervals.tsv 2>intervals.log
