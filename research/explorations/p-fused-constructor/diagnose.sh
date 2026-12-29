#!/usr/bin/env bash
# A narrow, separate count of Quick::build including callees; no simulated caches.
# The challenge files are whole program instructions including startup.
set -euo pipefail
w=$1 arm=$2
dir=$w/results/$arm
mkdir -p "$dir"
bin=$w/bin/split-$arm
sha256sum "$bin" >"$dir/probe.sha256"
count() {
    local name=$1 file=$2
    shift 2
    local out
    out=$(mktemp)
    valgrind --tool=callgrind -q --callgrind-out-file="$out" "$@" "$bin" 1 1 "$file" >"$dir/$name.stdout"
    awk -v key="$name" '/^summary:/{print key, $2; ok = $2 > 0}END{exit !ok}' "$out"
    rm "$out"
}
{
    for name in turns-near turns-far pads-exact pads-excess; do
        count "$name" "$w/cases/$name.bz2"
    done
    if [[ $arm != S ]]; then
        count quick corpora/wikidata.bz2 --collect-atstart=no '--toggle-collect=*quick*Quick*build*'
    fi
} >"$dir/instructions.txt"
