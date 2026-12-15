#!/usr/bin/env bash
# wiki and ref are siblings of d; no timings here.
set -euo pipefail
d=$(realpath "$1")
shift
for arm in "$@"; do
    python3 -B stage.py "$d/check-$arm" "$arm" check >"$d/check-$arm.build" 2>&1
    bin="$d/check-$arm/probe"
    if [[ "$arm" == stock ]]; then
        "$bin" "$d/../wiki" "$d/../ref" > "$d/expected"
        sha256sum "$d/expected"
        wc -c "$d/expected"
    else
        "$bin" "$d/../wiki" "$d/../ref" | cmp - "$d/expected"
    fi
    echo "$arm ok"
done
