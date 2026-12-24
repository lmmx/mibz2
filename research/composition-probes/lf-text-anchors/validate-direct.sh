#!/bin/bash
set -euo pipefail
D=$(dirname "$(realpath "$0")")
bin=$(git rev-parse --show-toplevel)/target
cd "$D"
python3 cases.py "$1" > data/cases.txt
for mode in 1 2 12; do
    exe=$bin/jump-direct/target/release/mibz2
    if [[ $mode == 12 ]]; then exe=$bin/jump-final/target/release/mibz2; fi
    for panel in seams tail; do
        "$exe" "$1/$panel".{bz2,raw} "$mode" 1 0 4 > "data/$panel-$mode.tsv" 2> "data/$panel-$mode.txt"
    done
    if [[ $mode == 12 ]]; then
        "$exe" "$1/tiny".{bz2,raw} "$mode" damage 2> data/damage-12.txt
    fi
done
