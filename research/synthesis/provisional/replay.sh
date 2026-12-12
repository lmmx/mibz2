#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
w=${1:?absolute scratch}
data=${2:?absolute fixtures}
if [ ! -f "$w/target/floor/reorder.bin" ]; then bash ../rotate/inputs.sh "$w" "$data";fi
source ../two_heads/common.sh
rev=259ff95cbda531b41245de5f77b520d7200856c7
git cat-file -e "$rev^{commit}" 2>/dev/null || git fetch -q --no-tags origin "$rev"
git show "$rev:research/composition-probes/provisional-rank-groups/data.tsv.gz" >"$v/reference.gz"
g++ "${flags[@]}" tiny.cpp -o "$v/pmini"
"$v/pmini"|diff -u tiny.txt -
g++ "${flags[@]}" -fopenmp verify.cpp -o "$v/pcheck"
OMP_NUM_THREADS=${3:-3} "$v/pcheck" "$datafile" | cmp trial.csv -
python3 prices.py trial.csv "$v/reference.gz"|diff -u prices.txt -
