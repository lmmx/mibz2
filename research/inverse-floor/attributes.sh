#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -mpclmul -mavx2 -mbmi2 -Wall -Wextra -Werror -pedantic attributes.cpp -o "$d/attributes"
"$d/attributes" ../../corpora/wikidata.bz2 "$d"/floor/attributes.bin >attributes.log 2>&1
sha256sum "$d"/floor/attributes.bin >>attributes.log
