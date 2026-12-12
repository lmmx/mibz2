#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
dir=$(mktemp -d)
inc=../../../docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
g++ -O3 -std=c++17 -Wall -Wextra -Werror -I"$inc" -mbmi2 -mavx2 -mpopcnt joints.cpp -o "$dir/test"
"$dir/test" | diff -u synthetic.csv -
"$dir/test" "$1/blocks" audit | diff -u actual.txt -
