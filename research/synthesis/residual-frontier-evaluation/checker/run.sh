#!/bin/sh
# Reproduce data/: WINDOWS_DIR is bench-data:windows/wikidata-20261019 (with wikidata.json).
# sh run.sh WINDOWS_DIR WORK_DIR   (a few minutes; C++17 and Python's standard library)
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../../.." && pwd)
mkdir -p "$2" "$here/../data"
python3 -I "$root/docs/journal/2026-12-05-algebra-of-computational-structures/assembly-checks/assembly_open_prepare.py" "$1" "$2/blocks"
c++ -O2 -std=c++17 "$root/research/synthesis/interval-cut-position-census/checker/prep.cpp" -o "$2/prep"
"$2/prep" "$2/cols" $(ls "$2"/blocks/*.block | sort)
c++ -O2 -std=c++17 "$here/frontier.cpp" -o "$2/frontier"
"$2/frontier" selftest > "$here/../data/c1.txt"
"$2/frontier" census "$2/cols/heldout" 116 heldout > "$here/../data/frontier-heldout.tsv"
"$2/frontier" census "$2/cols/train" 117 train > "$here/../data/frontier-train.tsv"
cd "$here/../data" && python3 -I ../checker/summarise.py frontier-heldout.tsv frontier-train.tsv > summary.txt
sha256sum c1.txt frontier-heldout.tsv frontier-train.tsv summary.txt > SHA256SUMS
