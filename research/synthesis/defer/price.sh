#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
w=${1:?absolute scratch}
d=${2:?absolute data}
p=$w/research/inverse-floor
python3 timing.py "$w"
g++ -O3 -std=c++20 -mpclmul -mavx2 -mbmi2 -Wall -Wextra -Werror -pedantic -I"$p" "$w/price.cpp" -o "$w/price"
taskset -c "$(python3 -c 'import os; print(min(os.sched_getaffinity(0)))')" "$w/price" "$d/wiki.bz2"
