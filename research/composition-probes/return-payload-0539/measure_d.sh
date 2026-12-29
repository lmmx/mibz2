#!/usr/bin/env bash
set -euo pipefail
D=$(dirname "$0")
arm=$1
raw=$2
if test "${3:-}" != 'built'; then
    bash "$D/export.sh" "$arm" > "$raw/export-$arm.txt" 2>"$raw/$arm-path.csv" || { tail -10 "$raw/$arm-path.csv"; exit 1; }
    python3 "$D/stage.py" "$W" "$arm" probe
    python3 "$D/stage.py" "$W" "$arm" direct
fi
test ! -e "$raw/$arm.txt"
python3 "$D/paired.py" "$W" "$arm" "$raw/$arm" |tee "$raw/$arm.txt"
bash "$D/traffic.sh" "$arm" "$raw/cg-$arm"
python3 "$D/traffic_price.py" "$raw/cg-stock.cg.gz" "$raw/cg-$arm.cg.gz" >"$raw/$arm-traffic.txt"
