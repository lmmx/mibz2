#!/usr/bin/env bash
set -euo pipefail
d=$(realpath "$1")
host=$2
shift 2
jobs=()
for label in "$@"; do
    python3 -B stage.py "$d" "$label" "$host" >"$d/$label.log" 2>&1 &
    jobs+=("$!")
done
for job in "${jobs[@]}"; do wait "$job"; done
