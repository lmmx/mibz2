#!/usr/bin/env bash
set -euo pipefail
# From the investigation directory. Pass the input path and decoded length.
tree=$1/$2-$3
tag=$2-$3-$4
valgrind --tool=callgrind --branch-sim=yes --dump-instr=yes --dump-line=no --callgrind-out-file="$1/$tag.cg" "$tree/driver" "$5" whole 4 1 "$6" 4 > "$1/$tag.log" 2>&1
python3 profile.py "$tree" "$tree/driver" "$1/$tag.cg" > "$tag.tsv"
grep -E '^\{' "$1/$tag.log"
