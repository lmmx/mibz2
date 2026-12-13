#!/bin/bash
# Supply verified reorder.bin from ../rank-issue-lead/reproduce.sh at repository root.
set -euo pipefail
input=$(realpath "${1:?path to reorder.bin}")
p="$PWD/research/composition-probes/provisional-rank-groups"
a="$p/../rank-issue-lead"
mkdir -p target
d=$(mktemp -d "$PWD/target/partial.XXXXXX")
echo "Outputs under $d"
git archive 02c92e2fc376bd95ebad95ba0b3991c8f0306ade research/inverse-floor | tar xf - -C "$d"
echo "9ba70ae13879937e66db19905791cf23be81731e040f24745bbc7db8f8d4e1c7  $input" | sha256sum -c -
g++ -std=c++20 -Wall -Wextra -Werror -pedantic -mavx2 -mbmi2 -mpopcnt -O3 -fopenmp \
    -I"$d/research/inverse-floor" -I"$a" "$p/patch.cpp" -o "$d/patch"
OMP_NUM_THREADS=${OMP_NUM_THREADS:-3} "$d/patch" "$input" > "$d/data.tsv"
cmp <(gzip -dc "$p/data.tsv.gz") "$d/data.tsv"
python3 "$p/report.py" "$a/results/costs.tsv.gz" "$d/data.tsv" | tee "$d/report.txt"
cmp "$p/report.txt" "$d/report.txt"
