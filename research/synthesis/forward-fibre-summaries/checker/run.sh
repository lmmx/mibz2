#!/bin/sh
# Reproduce data/: WINDOWS_DIR is bench-data:windows/wikidata-20261019 (with wikidata.json).
# sh run.sh WINDOWS_DIR WORK_DIR   (about 2 minutes; C++17 with -mpclmul, Python's standard library)
# c1.txt and census-*.tsv regenerate byte for byte; price-heldout.tsv is a timing on this host.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../../.." && pwd)
mkdir -p "$2"
python3 -I "$root/docs/journal/2026-12-05-algebra-of-computational-structures/assembly-checks/assembly_open_prepare.py" "$1" "$2/blocks"
c++ -O2 -std=c++17 "$root/research/synthesis/interval-cut-position-census/checker/prep.cpp" -o "$2/prep"
"$2/prep" "$2/cols" $(ls "$2"/blocks/*.block | sort)
c++ -O2 -std=c++17 -mpclmul "$here/forward.cpp" -o "$2/forward"
"$2/forward" selftest > "$here/../data/c1.txt"
"$2/forward" census "$2/cols/heldout" 116 heldout "$2/blocks" > "$here/../data/census-heldout.tsv"
"$2/forward" census "$2/cols/train" 117 train "$2/blocks" > "$here/../data/census-train.tsv"
taskset -c 2 "$2/forward" price "$2/cols/heldout" 116 heldout 7 > "$here/../data/price-heldout.tsv"
cd "$here/../data" && sha256sum c1.txt census-heldout.tsv census-train.tsv > SHA256SUMS
