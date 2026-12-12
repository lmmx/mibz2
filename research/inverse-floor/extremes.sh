#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
g++ -std=c++20 -O3 -Wall -Wextra -pedantic -Werror -mpopcnt -mbmi2 extremes.cpp -o ../../target/extremes
../../target/extremes ../../corpora/wikidata.bz2 >extremes.tsv 2>extremes.log
