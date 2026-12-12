#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -Wall -Wextra -Werror -pedantic -fopenmp -mavx2 -mbmi2 -mpopcnt incumbent.cpp -o "$d/incumbent"
"$d/incumbent" "$d/floor/phase.bin" "${1:-3}" >incumbent.tsv 2>incumbent.log
g++ -std=c++20 -O3 -Wall -Wextra -Werror -pedantic -mavx2 -mbmi2 -mpopcnt incumbent_test.cpp -o "$d/incumbent-test"
"$d/incumbent-test" >incumbent_test.log
