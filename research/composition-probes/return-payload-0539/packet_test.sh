#!/usr/bin/env bash
set -euo pipefail
D=$(dirname "$0")
raw=$1
python3 "$D/stage.py" "$W" e2s probe
python3 "$D/stage.py" "$W" e2s direct
test ! -e "$raw/e2s.txt"
python3 "$D/paired.py" "$W" e2s "$raw/e2s" train c3 |tee "$raw/e2s.txt"
bash "$D/traffic.sh" e2s "$raw/cg-e2s"
python3 "$D/traffic_price.py" "$raw"/cg-{c3,e2s}.cg.gz >"$raw/e2s-traffic.txt"
