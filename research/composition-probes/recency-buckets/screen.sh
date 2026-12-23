#!/usr/bin/env bash
set -euo pipefail
d=$(realpath "$1")
shift
for name in "$@";do
    for c in random records;do
        log="data/$name-quick-$c.tsv"
        test ! -e "$log"
        taskset -c 2 "$d/$name/probe" "$d/$c" 4 7 2 > "$log"
        python3 -B score.py "$log"
    done
done
