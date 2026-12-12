#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
g++ -std=c++20 -O3 -Wall -Wextra -pedantic -Werror -mpopcnt -mbmi2 countsets.cpp -o ../../target/countsets
../../target/countsets ../../corpora/wikidata.bz2 >countsets.tsv 2>countsets.log
