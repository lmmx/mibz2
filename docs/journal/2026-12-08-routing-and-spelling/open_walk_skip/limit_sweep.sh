#!/bin/sh
# LIMIT sweep of the cliff model with induction counters.
# Copies lane_reuse.cpp, lane_dictionary.hpp and cliff.cpp into $WORK/L<limit>, changes only the
# run-width test (16 -> L), counts elimination steps and thick nodes in Dictionary::build, and
# prints them with the cliff table. Usage: limit_sweep.sh WORK LIMIT... -- WINDOW...
set -e
here=$(cd "$(dirname "$0")" && pwd)
inc=$here/../bwt_surface_and_output_cuts/cuts
work=$1; shift
limits=""; while [ "$1" != "--" ]; do limits="$limits $1"; shift; done; shift
for L in $limits; do
  d=$work/L$L; mkdir -p "$d"
  sed "s/r.len <= 16/r.len <= $L/" "$here/lane_reuse.cpp" > "$d/lane_reuse.cpp"
  sed -e "s/r.len>16/r.len>$L/" \
      -e 's/int spelling=0, rules=0, bands=0;/int spelling=0, rules=0, bands=0; long steps=0, thick=0;/' \
      -e 's/int ns=int(nodes.size());/int ns=int(nodes.size()); thick=ns;/' \
      -e 's/rem-=std::min(a.w,b.w);/rem-=std::min(a.w,b.w); ++steps;/' \
      "$here/lane_dictionary.hpp" > "$d/lane_dictionary.hpp"
  sed -e 's/std::uint64_t visits = 0, blocks = 0, mm = 0, codes = 0, dict_bytes = 0, pieces = 0;/std::uint64_t visits = 0, blocks = 0, mm = 0, codes = 0, dict_bytes = 0, pieces = 0, steps = 0, thick = 0, words = 0;/' \
      -e 's/++blocks; mm += g.m;/++blocks; mm += g.m; steps += g.dict.steps; thick += g.dict.thick; words += g.dict.spelling;/' \
      -e 's/    return !blocks;/    std::printf("LIMIT %d: induction steps %llu, thick nodes %llu, long spelling bytes %llu\\n", LIMITV, (unsigned long long)steps, (unsigned long long)thick, (unsigned long long)words);\n    return !blocks;/' \
      "$here/cliff.cpp" > "$d/cliff.cpp"
  g++ -O2 -std=c++17 -march=native -DLIMITV=$L -I"$inc" -I"$d" "$d/cliff.cpp" -o "$d/cliff"
  "$d/cliff" "$@" > "$d/out.txt"
  echo "== LIMIT $L"; grep -E "^(blocks|LIMIT)" "$d/out.txt"; grep -E "^(256K|2M) " "$d/out.txt" | grep -E " 4.00 | 2.38 s"
done
