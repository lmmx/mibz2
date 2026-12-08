#!/bin/sh
# Reproduce data/: WINDOWS_DIR is bench-data:windows/wikidata-20261019 (with wikidata.json).
# sh run.sh WINDOWS_DIR WORK_DIR   (under a minute after preparation; C++17 and Python's standard library)
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../../.." && pwd)
mkdir -p "$2"
python3 -I "$root/docs/journal/2026-12-05-algebra-of-computational-structures/assembly-checks/assembly_open_prepare.py" "$1" "$2/blocks"
c++ -O2 -std=c++17 "$root/research/synthesis/interval-cut-position-census/checker/prep.cpp" -o "$2/prep"
"$2/prep" "$2/cols" $(ls "$2"/blocks/*.block | sort)
c++ -O2 -std=c++17 "$here/censuses.cpp" -o "$2/censuses"
d="$here/../data"
"$2/censuses" selftest > "$d/selftest.txt"
"$2/censuses" census "$2/cols/heldout" 116 heldout "$d/floors-heldout.tsv" > "$d/blocks-heldout.tsv"
"$2/censuses" census "$2/cols/train" 117 train "$d/floors-train.tsv" > "$d/blocks-train.tsv"
cd "$d" && python3 -I ../checker/summarise.py blocks-heldout.tsv blocks-train.tsv floors-heldout.tsv floors-train.tsv > summary.txt
gzip -n -9 -f floors-heldout.tsv floors-train.tsv
sha256sum selftest.txt blocks-heldout.tsv blocks-train.tsv floors-heldout.tsv.gz floors-train.tsv.gz summary.txt > SHA256SUMS
