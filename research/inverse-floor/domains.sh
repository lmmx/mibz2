#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -Wall -Wextra -Werror -pedantic -mavx2 -mbmi2 -mpopcnt domains.cpp -o "$d/domains"
"$d/domains" "$d/floor/reorder.bin" >domains.tsv 2>domains.log
