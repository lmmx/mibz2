#!/usr/bin/env bash
set -euo pipefail
D=$(dirname "$0")
raw=$1
name=${2:-incoming}
src=$D
if [[ $name == displace ]]; then
    python3 "$D/displace.py" "$W"
    src=$W
fi
rustc --edition=2021 -O -Ctarget-cpu=x86-64-v3 -Ccodegen-units=1 -Cdebuginfo=line-tables-only "$src/$name.rs" -o "$W/$name"
sha256sum "$W/$name" "$W/train.bin" > "$raw/$name.sha"
test ! -e "$raw/$name.csv.gz"
taskset -c 2 "$W/$name" "$W/train.bin" 11 |gzip -nc >"$raw/$name.csv.gz"
valgrind --tool=callgrind --cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=2097152,16,64 --callgrind-out-file="$W/$name.cg" "$W/$name" "$W/train.bin" 1 2>"$raw/$name.log" |gzip -nc >"$raw/$name-check.csv.gz"
gzip -nc "$W/$name.cg" >"$raw/$name.cg.gz"
