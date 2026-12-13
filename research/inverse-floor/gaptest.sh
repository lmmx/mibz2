#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
g++ -std=c++20 -O3 -mpopcnt -Wall -Wextra -Werror -pedantic gaptest.cpp -o ../../target/gaptest
../../target/gaptest >gaptest.tsv
