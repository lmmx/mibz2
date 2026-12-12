#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
inc=$PWD/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$(realpath "${1:?scratch from diagonal/replay.sh}")
cd research/synthesis/chains
g++ -O3 -mavx2 -mbmi2 -std=c++17 -I"$inc" -Wall -Wextra -Werror check.cpp -o "$w/pathcheck"
"$w/pathcheck" chain >"$w/paths-chain.csv"
cmp chain.csv "$w/paths-chain.csv"
"$w/pathcheck" "$w/blocks" 431 16 >"$w/paths.csv" 2>"$w/paths.log"
cmp paths.csv "$w/paths.csv"
cmp paths.log "$w/paths.log"
python3 summary.py
