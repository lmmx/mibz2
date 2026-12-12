#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -Wall -Wextra -Werror -pedantic minor.cpp -o "$d/minor"
"$d/minor" "$d"/floor/attributes.bin >minor.txt
