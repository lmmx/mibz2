#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
g++ -std=c++20 -O3 -Wall -Wextra -pedantic -Werror -mpopcnt -mbmi2 avoidance.cpp -o ../../target/avoidance
../../target/avoidance ../../corpora/wikidata.bz2 >avoidance.tsv 2>avoidance.log
