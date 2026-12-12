#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
g++ -std=c++20 -O3 -Wall -Wextra -pedantic -Werror -mpopcnt -mbmi2 return.cpp -o ../../target/return
../../target/return ../../corpora/wikidata.bz2 >return.tsv 2>return.log
