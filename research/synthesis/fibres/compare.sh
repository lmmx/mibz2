#!/usr/bin/env bash
set -eu
cd "$(dirname "$0")"
w=${1:?absolute fixture directory}
t=${2:?dedicated scratch directory}
mkdir -p "$t"
rev=0e554bcda55c067b655e3d02d70ed36730486b2c
base=$(git rev-parse --show-toplevel)
git -C "$base" cat-file -e "$rev^{commit}" 2>/dev/null || git -C "$base" fetch -q --no-tags origin "$rev"
git -C "$base" archive "$rev" research/inverse-floor |tar -xC "$t"
(
  cd "$t"/research/inverse-floor
  g++ -std=c++20 -O3 -Wall -Wextra -pedantic pivot.cpp -o "$t/pivot"
  "$t/pivot" "$w/wiki.bz2" ports.tsv guided.tsv "$t/pivot.bz2" "$t/circuits.tsv" >"$t/pivot.tsv"
  cmp pivot.tsv "$t/pivot.tsv"
  cmp circuits.tsv "$t/circuits.tsv"
)
test "$(sha256sum "$t/pivot.bz2"|cut -d' ' -f1)" = 5563e3a2a76e15132cb5f3568d2119f086cd121eb4001f2c3afd19741ab4c0a4
python3 frame.py "$w" "$t" > "$t/fibre-lib.txt"
cmp lib.txt "$t/fibre-lib.txt"
inc=$base/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
g++ -std=c++17 -O3 -mbmi2 -mavx2 -mpopcnt -Wall -Wextra -Werror -I"$inc" sparse.cpp -o "$t/sparse"
"$t/sparse" "$w/blocks" "$t/changed" 4 8 12 >"$t/sparse.csv"
cmp sparse.csv "$t/sparse.csv"
python3 sparse.py "$t/sparse.csv"
