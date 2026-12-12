#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -Wall -Wextra -Werror -pedantic greedy.cpp -o "$d/greedy"
"$d/greedy" "$d"/floor/attributes.bin 0 16 >greedy.txt 2>greedy.log
