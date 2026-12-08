#!/bin/sh
# Reproduce data/: WINDOWS_DIR is bench-data:windows/wikidata-20261019 (with wikidata.json).
# sh run.sh WINDOWS_DIR WORK_DIR   (about one minute after preparation; C++17 and Python's standard library)
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../../.." && pwd)
mkdir -p "$2"
python3 -I "$root/docs/journal/2026-12-05-algebra-of-computational-structures/assembly-checks/assembly_open_prepare.py" "$1" "$2/blocks"
c++ -O2 -std=c++17 "$root/research/synthesis/interval-cut-position-census/checker/prep.cpp" -o "$2/prep"
"$2/prep" "$2/cols" $(ls "$2"/blocks/*.block | sort)
c++ -O2 -std=c++17 "$here/induction.cpp" -o "$2/induction"
"$2/induction" selftest > "$here/../data/c1.txt"
"$2/induction" census "$2/cols/heldout" 116 heldout > "$here/../data/induction-heldout.tsv"
"$2/induction" census "$2/cols/train" 117 train > "$here/../data/induction-train.tsv"
cd "$here/../data" && python3 -I ../checker/summarise.py induction-heldout.tsv induction-train.tsv > summary.txt
sha256sum c1.txt induction-heldout.tsv induction-train.tsv summary.txt > SHA256SUMS
