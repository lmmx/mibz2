#!/bin/bash
set -eu
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -Wall -Wextra -Werror -pedantic -mavx2 -mbmi2 -mpopcnt shorten.cpp -o "$d/shorten"
"$d/shorten" "$d/floor/"{room,phase,shorten}.bin >shorten.tsv 2>shorten.log
