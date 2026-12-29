#!/usr/bin/env bash
set -euo pipefail
D=$(dirname "$0")
out=$1
shift
for arm in "$@"; do
    file="damage-$arm"
    test ! -e "$out/$file.csv.gz"
    python3 "$D/stage.py" "$W" "$arm" damage >"$W/$arm.damage.log" 2>&1 || { tail -n25 "$W/$arm.damage.log"; exit 1; }
    "$W/$arm-damage" "$W" "$file.bin" 2>"$out/$file.txt" |gzip -n >"$out/$file.csv.gz"
    (cd "$W";sha256sum "$file.bin" damage.bin clean.bin) | tee -a "$out/$file.txt"
    if [[ "$arm" != stock ]]; then
        cmp "$W/damage-stock.bin" "$W/$file.bin"
        cmp "$out/damage-stock.csv.gz" "$out/$file.csv.gz"
    fi
done
