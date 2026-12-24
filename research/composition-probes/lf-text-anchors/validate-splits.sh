#!/bin/bash
# Assertions and counts only. Run the compiled executables in separate groups.
set -euo pipefail
D=$(dirname "$(realpath "$0")")
exe=$(git rev-parse --show-toplevel)/target
cd "$D"
dir=$1
group=$2
for split in held tail; do
    if [[ $split == held ]]; then name=held; base=$dir/wiki
    else name=distinct; base=$dir/tail; fi
    case "$group" in
    A)
        "$exe/powers" "$split" "$base".{bz2,raw} > data/"$name".tsv
        "$exe/frontier" "$split" "$base".{bz2,raw} > data/b-"$name".tsv
        "$exe/overlap-normal" "$split" "$base".{bz2,raw} > data/g-normal-"$name".tsv
        "$exe/pruned" "$split" "$base".{bz2,raw} > data/h-"$name".tsv ;;
    C) "$exe/sparse" "$split" "$base".{bz2,raw} > data/c-"$name".tsv ;;
    E) "$exe/adaptive" "$split" "$base".{bz2,raw} data/choices.tsv > data/e-"$name".tsv ;;
    F) "$exe/cover" "$split" "$base".{bz2,raw} > data/f-"$name".tsv ;;
    *) exit 2 ;;
    esac
done
