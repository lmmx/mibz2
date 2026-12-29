#!/usr/bin/env bash
# Probe full streams, fixed worker count, no timing. Keep split raw peaks and retained state.
set -euo pipefail
w=$1
shift
files=("$w"/cases/{witness,handoff,turns-near,turns-far,pads-exact,pads-excess,down-3,up-9}.bz2 corpora/wikidata.bz2 target/cfe-join/in/h06.bz2)
for arm; do
    out=$w/results/$arm
    mkdir -p "$out"
    RETAINED=1 "$w/bin/split-$arm" 1 1 "${files[@]}" >"$out/screen.txt"
    "$w/bin/compare-$arm" whole 1 "${files[@]}" >"$out/exact.txt"
    if [[ $arm != S ]]; then
        cmp "$w/results/S/exact.txt" "$out/exact.txt"
    fi
done
