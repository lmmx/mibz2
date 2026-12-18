#!/usr/bin/env bash
# n interleaved rounds; each round runs every arm (order rotated) on every cell; each process
# decodes twice and the first (warm-up) line is discarded.
set -euo pipefail
n=${1:-7}; out=${2:-/home/user/wlc-results/timing.txt}
arms=(s8q32 s8q16 s12q16 s16q16 g16q16)
mkdir -p "$(dirname "$out")"
for r in $(seq 0 $((n-1))); do
  for b in def jcc; do
    for cell in "wikidata-x4 1" "wikidata-x4 4"; do
      set -- $cell
      for i in 0 1 2 3 4; do
        a=${arms[$(( (i + r) % 5 ))]}
        line=$(/home/user/wlc-targets/$a-$b/release/examples/wide_lane_chase /home/user/corp/$1.bz2 $2 2 | tail -1)
        echo "round=$r build=$b arm=$a corpus=$1 $line" >> "$out"
      done
    done
  done
done
