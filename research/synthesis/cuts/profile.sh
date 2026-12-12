#!/usr/bin/env bash
set -euo pipefail
inc=$(git rev-parse --show-toplevel)/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
dir=${1:?fixtures}
w=${2:?scratch}
mkdir -p "$w"
g++ -O3 -std=c++17 -Wall -Wextra -Werror -I"$inc" -mbmi2 -mavx2 -mpopcnt -I"$vd/include" -g -DNDEBUG -Wno-unused-variable -Wno-unused-parameter -Wno-unused-but-set-variable bill.cpp -o "$w/bill"
"$w/bill" "$dir/blocks" 3
run_profiler --collect-atstart=no --callgrind-out-file="$w/bill.cg" "$w/bill" "$dir/blocks" 3
callgrind_annotate --inclusive=yes --auto=no "$w/bill.cg" |sed -n '1,55p' | sed 's/[[:blank:]]*$//' > bill.ir
