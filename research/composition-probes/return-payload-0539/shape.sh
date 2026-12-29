#!/usr/bin/env bash
set -euo pipefail
D=$(dirname "$0")
raw=$1
n=$2
rustc --edition=2021 -O "$D/shape.rs" -o "$W/shape"
test ! -e "$raw/h$n.csv.gz"
taskset -c 2 "$W/shape" "$W/train.fr.edited" "$n" |gzip -nc >"$raw/h$n.csv.gz"
python3 "$D/shape.py" "$raw/h$n.csv.gz"|tee "$raw/h$n.txt"
