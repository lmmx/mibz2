#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
g++ -std=c++20 -O3 -mpopcnt -Wall -Wextra -Werror -pedantic mountain.cpp -o ../../target/mountain
../../target/mountain >mountain.tsv
