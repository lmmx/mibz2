#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
g++ -std=c++20 -O3 -Wall -Wextra -pedantic -Werror -mpopcnt -mbmi2 joinwords.cpp -o ../../target/joinwords
../../target/joinwords ../../corpora/wikidata.bz2 ../../target/floor/joinwords.bin >joinwords.tsv 2>joinwords.log
sha256sum ../../target/floor/joinwords.bin >>joinwords.log
