#!/usr/bin/env bash
# From the repository root: bash research/composition-probes/process-clock-staleness/run.sh /absolute/new/directory
set -euo pipefail
p=$PWD/research/composition-probes/process-clock-staleness
d=${1:?new absolute directory}
[[ $d == /* && ! -e $d ]]
mkdir -p "$d"
cfg=/boot/config-$(uname -r)
{ grep -h '^CONFIG_HZ=' "$cfg" 2>/dev/null || zcat /proc/config.gz | grep '^CONFIG_HZ='; } >"$d/hz.txt"
uname -r >"$d/kernel.txt"
g++ -O2 -std=c++20 -Wall -Wextra -Werror -pedantic -fopenmp "$p/stale.cpp" -o "$d/stale"
cpus=$(python3 -c 'import os; a=sorted(os.sched_getaffinity(0)); assert len(a)>=4; print(",".join("{%d}" % i for i in a[:4]))')
export OMP_NUM_THREADS=4 OMP_PROC_BIND=true OMP_PLACES=$cpus OMP_DYNAMIC=false OMP_WAIT_POLICY=ACTIVE
"$d/stale" >"$d/stale.csv"
python3 "$p/score.py" "$d" | tee "$d/outcome.txt"
