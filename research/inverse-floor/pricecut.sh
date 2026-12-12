#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
g++ -std=c++20 -O3 -Wall -Wextra -pedantic -Werror -mpopcnt -mbmi2 pricecut.cpp -o ../../target/pricecut
../../target/pricecut ../../target/floor/sandwich.bin ../../target/floor/pricecut.bin >pricecut.tsv 2>pricecut.log
