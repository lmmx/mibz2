#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -Wall -Wextra -Werror -pedantic choicelevel.cpp -o "$d/choicelevel"
"$d/choicelevel" "$d"/floor/attributes.bin >choicelevel.tsv
