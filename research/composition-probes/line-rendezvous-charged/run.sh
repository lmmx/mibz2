#!/usr/bin/env bash
# From the repository root. Requires the two source objects, corpora/wikidata.bz2 and four allowed CPUs 0-3.
# Default: build, audit and rescore the recorded samples. Add `price` for fresh samples in scratch.
set -euo pipefail
p=$PWD/research/composition-probes/line-rendezvous-charged
d=${1:?new absolute directory}
[[ $d == /* && ! -e $d ]]
mkdir -p "$d"
git archive d5234fd9f044f532ac46c6a9de5d716f69a80e59 research/synthesis/line_dates |tar -xf - -C "$d"
git archive 97e537db228dbafdcd10e7d9c0d8f90bfc418cb2 research/inverse-floor |tar -xf - -C "$d"
echo "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915  corpora/wikidata.bz2" |sha256sum -c -
g++ -std=c++20 -O3 -mpclmul -mavx2 -mbmi2 -fopenmp -Wall -Wextra -Werror -pedantic \
    -I"$d/research/inverse-floor" -I"$d/research/synthesis/line_dates" "$p/charged.cpp" -o "$d/charged"
export OMP_NUM_THREADS=4 OMP_PROC_BIND=true 'OMP_PLACES={0},{1},{2},{3}' OMP_DYNAMIC=false OMP_WAIT_POLICY=ACTIVE
"$d/charged" corpora/wikidata.bz2 check >"$d/check.csv" 2>"$d/check.log"
grep -Fx 'blocks bytes calls copied plan 431 209700196 1962331 186630309 2373' "$d/check.log"
grep -Fx 'plans valid; collapsed dates rejected' "$d/check.log"
grep -Fx 'withheld copies: 246 wrong of 246 blocks needing copies' "$d/check.log"
python3 "$p/score.py" "$p" | diff -u "$p/results.txt" -
if [[ ${2:-audit} == price ]]; then
    "$d/charged" corpora/wikidata.bz2 price >"$d/cost.csv" 2>"$d/conditions.txt"
    cargo build -q --release --example bzcat
    python3 "$p/stock.py" "$PWD/target/release/examples/bzcat" corpora/wikidata.bz2 >"$d/stock.csv"
    python3 "$p/score.py" "$d"
fi
