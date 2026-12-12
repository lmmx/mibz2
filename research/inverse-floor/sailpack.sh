#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -Wall -Wextra -Werror -pedantic sailpack.cpp -o "$d/sailpack"
"$d/sailpack" ../../corpora/wikidata.bz2 "$d/floor/sail.bin" 2>sailpack.log
sha256sum "$d/floor/sail.bin" >>sailpack.log
