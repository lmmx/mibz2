#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -Wall -Wextra -Werror -pedantic paths.cpp -o "$d/paths"
"$d/paths" "$d"/floor/attributes.bin >paths.txt
