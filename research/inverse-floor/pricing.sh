#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -Wall -Wextra -Werror -pedantic -O3 -mpopcnt -mbmi2 -fopenmp pricing.cpp -o "$d/pricing"
"$d/pricing" "$d/floor/"{densecut,prices}.bin "${1:-3}" >pricing.tsv 2>pricing.log
sha256sum "$d/floor/prices.bin" >>pricing.log
g++ -std=c++20 -Wall -Wextra -Werror -pedantic -O3 -mpopcnt -mbmi2 -mavx2 pricing_test.cpp -o "$d/pricing-test"
"$d/pricing-test" >pricing_test.log
