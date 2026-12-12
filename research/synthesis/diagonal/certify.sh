#!/usr/bin/env bash
set -euo pipefail
w=${1:?directory with grammar.sh release library}
data=${2:?directory containing wiki.bz2}
d=$(cd "$(dirname "$0")" && pwd)
bzip2 -dc "$data/wiki.bz2" >"$w/gold"
rustc --edition=2021 -C opt-level=3 -C codegen-units=1 "$d/certify.rs" --extern "mibz2=$w/libmibz2.rlib" -o "$w/certify"
mapfile -t sizes < <(tail -n+2 "$d/projection.csv"|cut -d, -f8)
"$w/certify" "$data/wiki.bz2" "$w/gold" "${sizes[@]}"
