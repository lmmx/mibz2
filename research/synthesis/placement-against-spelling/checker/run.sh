#!/bin/sh
# Reproduce data/: WINDOWS_DIR is bench-data:windows/wikidata-20261019 (with wikidata.json).
# sh run.sh WINDOWS_DIR WORK_DIR
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../../.." && pwd)
mkdir -p "$2"
python3 -I "$root/docs/journal/2026-12-05-algebra-of-computational-structures/assembly-checks/assembly_open_prepare.py" "$1" "$2/blocks"
c++ -O2 -std=c++17 "$root/research/synthesis/interval-cut-position-census/checker/prep.cpp" -o "$2/prep"
"$2/prep" "$2/cols" $(ls "$2"/blocks/*.block | sort)
c++ -O2 -std=c++17 "$here/fields.cpp" -o "$2/fields"
python3 -I "$here/c1_lemma.py" > "$here/../data/c1.txt"
"$2/fields" "$2/cols" heldout 116 > "$here/../data/fields-heldout.tsv"
"$2/fields" "$2/cols" train 117 > "$here/../data/fields-train.tsv"
"$2/fields" "$2/cols" heldout 116 audit > /dev/null
cd "$here/../data" && sha256sum c1.txt fields-heldout.tsv fields-train.tsv > SHA256SUMS
