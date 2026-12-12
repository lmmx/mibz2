#!/bin/bash
set -eu
cd "$(dirname "$0")"
base=$(git rev-parse --show-toplevel)
inc=$base/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$1
mkdir -p "$w"
python3 check.py "$w" >"$w/result.txt"
cmp checked.txt "$w/result.txt"
rustc --edition=2021 -Copt-level=3 --crate-type=rlib --crate-name=mibz2 "$base/src/lib.rs" -o "$w/libmibz2.rlib"
rustc --edition=2021 -Copt-level=3 --extern mibz2="$w/libmibz2.rlib" decoder.rs -o "$w/decoder"
"$w/decoder" "$w" | diff rust.txt -
g++ -std=c++17 -O3 -mavx2 -mbmi2 -mpopcnt -Wall -Wextra -Werror -I"$inc" pair.cpp -o "$w/search"
"$w/search" >"$w/pair.txt"
cmp pair.txt "$w/pair.txt"
