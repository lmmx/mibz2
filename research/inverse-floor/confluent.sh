#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
g++ -std=c++20 -O3 -Wall -Wextra -pedantic -Werror -mpopcnt -mbmi2 confluent.cpp -o ../../target/confluent
../../target/confluent ../../corpora/wikidata.bz2 >confluent.tsv 2>confluent.log
