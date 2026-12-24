#!/bin/bash
set -euo pipefail
D=$(dirname "$(realpath "$0")")
exe=$(git rev-parse --show-toplevel)/target
cd "$D"
for split in held tail; do
    if [[ $split == held ]]; then name=held; base=$1/wiki
    else name=distinct; base=$1/tail; fi
    time "$exe/collapse" "$split" "$base".{bz2,raw} > data/i-"$name".tsv
    time "$exe/seed" "$split" "$base".{bz2,raw} > data/j-seed-"$name".tsv
    time "$exe/schedule" "$split" "$base".{bz2,raw} > data/j-"$name".tsv
done
