#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
inc=$PWD/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$(realpath "${1:?scratch from diagonal/replay.sh}")
cd research/synthesis/trees
g++ -O3 -mavx2 -mbmi2 -std=c++17 -I"$inc" -Wall -Wextra -Werror test.cpp -o "$w/trees"
"$w/trees" chain >"$w/trees-chain.csv"
cmp chain.csv "$w/trees-chain.csv"
"$w/trees" "$w/blocks" 431 8 >"$w/trees.csv" 2>"$w/trees.log"
cmp trees.csv "$w/trees.csv"
cmp trees.log "$w/trees.log"
python3 totals.py
