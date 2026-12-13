#!/usr/bin/env bash
# From the repository root. Requires the two source objects and corpora/wikidata.bz2.
set -euo pipefail
p=$PWD/research/composition-probes/line-rendezvous
d=${1:?new absolute directory}
[[ $d == /* && ! -e $d ]]
mkdir -p "$d"
git archive d5234fd9f044f532ac46c6a9de5d716f69a80e59 research/synthesis/line_dates |tar -xf - -C "$d"
git archive 97e537db228dbafdcd10e7d9c0d8f90bfc418cb2 research/inverse-floor |tar -xf - -C "$d"
orig=$d/research/synthesis/line_dates
echo "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915  corpora/wikidata.bz2" |sha256sum -c -
flags=(-std=c++20 -O3 -mpclmul -mavx2 -mbmi2 -fopenmp -Wall -Wextra -Werror -pedantic -I"$d/research/inverse-floor" -I"$orig")
g++ "${flags[@]}" "$p/rendezvous.cpp" -o "$d/probe"
cpus=$(python3 -c 'import os; a=sorted(os.sched_getaffinity(0)); assert len(a)>=4; print(",".join("{%d}" % i for i in a[:4]))')
export OMP_NUM_THREADS=4 OMP_PROC_BIND=true OMP_PLACES=$cpus OMP_DYNAMIC=false OMP_WAIT_POLICY=ACTIVE
"$d/probe" corpora/wikidata.bz2 check >"$d/test.csv" 2>"$d/check.log"
sed '/^CPUs /d' "$p/conditions.txt" | diff -u - <(sed '/^CPUs /d' "$d/check.log")
python3 "$p/score.py" "$p" | diff -u "$p/results.txt" -
if [[ ${2:-audit} == price ]]; then
    "$d/probe" corpora/wikidata.bz2 price >"$d/cost.csv" 2>"$d/conditions.txt"
    g++ -O3 -std=c++20 -Wall -Wextra -Werror -pedantic -fopenmp "$p/clocks.cpp" -o "$d/clocks"
    "$d/clocks" >"$d/clocks.csv"
    python3 "$p/score.py" "$d"
fi
