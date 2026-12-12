#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
g++ -std=c++20 -O3 -Wall -Wextra -pedantic -Werror -mpopcnt -mbmi2 suffixes.cpp -o ../../target/suffixes
../../target/suffixes ../../corpora/wikidata.bz2 >suffixes.tsv 2>suffixes.log
