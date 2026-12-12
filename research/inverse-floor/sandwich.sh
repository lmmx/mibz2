#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
g++ -std=c++20 -O3 -Wall -Wextra -pedantic -Werror -mpopcnt -mbmi2 sandwich.cpp -o ../../target/sandwich
../../target/sandwich ../../corpora/wikidata.bz2 ../../target/floor/sandwich.bin >sandwich.tsv 2>sandwich.log
sha256sum ../../target/floor/sandwich.bin >>sandwich.log
