#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
w=${1:?built scratch}
d=${2:?absolute data}
p=$w/research/inverse-floor
g++ -O3 -std=c++20 -mpclmul -mavx2 -mbmi2 -Wall -Wextra -Werror -pedantic -I"$p" price.cpp -o "$w/price"
taskset -c "$(python3 -c 'import os; print(min(os.sched_getaffinity(0)))')" "$w/price" "$d/wiki.bz2"
