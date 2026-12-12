#!/bin/bash
set -eu
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -Wall -Wextra -Werror -pedantic opening.cpp -o "$d/opening"
"$d/opening" "$d/floor/"{reorder,saving}.bin >opening.tsv
