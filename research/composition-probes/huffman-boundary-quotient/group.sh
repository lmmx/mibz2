#!/usr/bin/env bash
set -euo pipefail
d=$(realpath "$1")
shift
pids=()
for a in "$@"; do
    python3 -B stage.py "$d/$a" "$a" >"$d/$a.build" 2>&1 &
    pids+=("$!")
done
for pid in "${pids[@]}"; do wait "$pid"; done
for a in "$@"; do
    sum=$("$d/$a/probe" "$d/../wiki" dump | sha256sum | cut -d' ' -f1)
    if [[ $a == *r ]]; then
        test "$sum" == 2258bc2edc58c4c46afb53162069adab0bbc9d4a7df416a6cf5827486a8b889d
    else
        test "$sum" == 3bd441fd02c34e4665fc0a0a3097658a0da7e14171c035d107e1f5e196305f8c
    fi
    echo "$a exact"
done
