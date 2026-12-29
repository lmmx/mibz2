#!/usr/bin/env bash
# Compare per file at one worker, with no previous decoder state.
set -euo pipefail
w=$1
shift
for a; do
    mkdir -p "$w/results/$a"
    RETAINED=1 "$w/bin/split-$a" 1 1 "$w"/singles/*.bz2 >"$w/results/$a/singles.txt"
    [[ $(wc -l <"$w/results/$a/singles.txt") == 573 ]]
done
