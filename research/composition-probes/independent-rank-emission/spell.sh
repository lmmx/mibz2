#!/usr/bin/env bash
set -euo pipefail
p=$(cd "$(dirname "$0")" && pwd)
for case in D:wiki J:wiki J:h06 D:h06; do
    layout=${case%:*}
    cell=${case#*:}
    src="$S/dump"
    if [[ $cell == h06 ]]; then src="$S/dump-h06"; fi
    taskset -c 2 "$S/E5-$layout/clock" "$src" "$layout" "$cell" > "$p/evidence/E5-$layout-$cell.txt"
done
