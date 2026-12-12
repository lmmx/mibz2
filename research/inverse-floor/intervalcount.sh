#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
g++ -std=c++20 -O3 -Wall -Wextra -pedantic -Werror -mpopcnt -mbmi2 intervalcount.cpp -o ../../target/intervalcount
../../target/intervalcount ../../corpora/wikidata.bz2 >intervalcount.tsv 2>intervalcount.log
