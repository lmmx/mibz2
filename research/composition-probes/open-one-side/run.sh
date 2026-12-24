#!/usr/bin/env bash
set -euo pipefail
p=research/composition-probes/open-one-side
w=target/open-one-side
bin=$w/source/target/release
case "$1" in
select) skip=0 ;;
held) skip=256; test -s "$w/winner" ;;
*) exit 2 ;;
esac
rustc --edition 2024 -C overflow-checks=yes -O "$p/bound.rs" -o "$w/bound"
"$bin/slice" "$w/prefix" "$w/$1.bz2" 256 "$skip"
bzip2 -dc "$w/$1.bz2" > "$w/raw"
"$bin/trace" "$w/$1.bz2" "$w/raw" > "$w/$1.trace"
"$w/bound" "$w/$1.trace" > "$w/$1.csv"
sha256sum "$w/$1.bz2" "$w/raw" "$w/$1.trace" "$w/$1.csv"
python3 "$p/score.py" "$w/$1.csv" "$w/winner" "$w/$1.txt"
