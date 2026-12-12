#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -fopenmp -Wall -Wextra -Werror -pedantic -O3 -mpopcnt -mbmi2 together.cpp -o "$d/together"
"$d/together" "$d/floor/densecut.bin" 18 431 "${1:-3}" >together.tsv 2>together.log
g++ -std=c++20 -Wall -Wextra -Werror -pedantic -O3 -mpopcnt -mbmi2 together_test.cpp -o "$d/together-test"
"$d/together-test" >together_test.log
