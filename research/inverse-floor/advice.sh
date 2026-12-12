#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -Wall -Wextra -Werror -pedantic advice.cpp -o "$d/advice"
"$d/advice" "$d"/floor/attributes.bin advice_path.tsv >advice.tsv
