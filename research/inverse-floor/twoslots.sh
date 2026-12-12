#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -Wall -Wextra -Werror -pedantic twoslots.cpp -o "$d/twoslots"
"$d/twoslots" "$d"/floor/{attributes,twoslots}.bin >twoslots.tsv
sha256sum "$d"/floor/twoslots.bin >twoslots.log
