#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
inc=$PWD/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$(realpath "${1:?absolute scratch path prepared by diagonal/replay.sh}")
cd research/synthesis/anonymous
for model in verify masked marginal; do
   name=$model
   if test "$model" = verify; then name=ports; fi
   g++ -O3 -std=c++17 -mpopcnt -mbmi2 -Wall -Wextra -Werror -I"$inc" "$model.cpp" -o "$w/anon-$model"
   "$w/anon-$model" "$w/blocks" >"$w/anon-$name.csv" 2>"$w/anon-$name.log"
   cmp "$name.csv" "$w/anon-$name.csv"
   cmp "$name.log" "$w/anon-$name.log"
   echo "passed $model"
done
