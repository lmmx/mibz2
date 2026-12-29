#!/usr/bin/env bash
set -euo pipefail
D=$(dirname "$0")
out=$1
test ! -e "$out/j-dev.jsonl"
python3 "$D/grid.py" "$W" train 8 12 fr f1 fj0 fj1 >"$out/j-dev.jsonl"
python3 "$D/grid_price.py" "$out/j-dev.jsonl" |tee "$out/j-dev.txt"
for pair in 'fj0 f1' 'fj1 fr' 'fj1 fj0'; do
    read -r arm ref <<<"$pair"
    python3 "$D/paired.py" "$W" "$arm" "$out/$arm-$ref" train "$ref" >"$out/$arm-$ref.txt"
    tail -2 "$out/$arm-$ref.txt"
done
