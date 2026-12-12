#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
g++ -std=c++20 -O3 -Wall -Wextra -pedantic -Werror -mpopcnt -mbmi2 aperture.cpp -o ../../target/aperture
../../target/aperture ../../corpora/wikidata.bz2 >aperture.tsv 2>aperture.log
