#!/bin/sh
# Reproduce data/: WINDOWS_DIR is bench-data:windows/wikidata-20261019; WORK_DIR is scratch.
#   sh checker/run.sh WINDOWS_DIR WORK_DIR
# Validation first (README §4): the C++ checker must equal the Python reference on the corpus.
set -eu
here=$(cd "$(dirname "$0")" && pwd); rec=$(dirname "$here"); journal=$(cd "$rec/../../../docs/journal/2026-12-08-routing-and-spelling" && pwd)
win=$(cd "$1" && pwd); work=$2; mkdir -p "$work"; work=$(cd "$work" && pwd)
c++ -std=c++17 -O2 "$here/windows.cpp" -o "$work/windows"
( cd "$work" && python3 -I "$here/reference.py" "$journal" cols.tsv expected.tsv >/dev/null && ./windows --columns cols.tsv > got.tsv && cmp got.tsv expected.tsv )
echo "validation: C++ equals the Python reference on $(wc -l < "$work/expected.tsv") runs"
for w in "$win"/w??.bin; do b=$(basename "$w" .bin); mkdir -p "$work/$b"; echo "$b"; done |
  xargs -P4 -I{} sh -c "cd '$work/{}' && T20_SEEDS=3 ../windows --wikidata '$win/{}.bin' 2> log.txt"
mkdir -p "$rec/data"
{ head -n1 "$work/w00/summary.csv"; for d in "$work"/w??; do tail -n+2 "$d/summary.csv"; done; } > "$rec/data/summary.csv"
{ echo "window,$(head -n1 "$work/w00/trace.csv")"; for d in "$work"/w??; do b=$(basename "$d").bin; awk -F, -v w="$b" 'NR>1 && $2==1 {print w","$0}' "$d/trace.csv"; done; } > "$work/trace.csv"
# seed 1: switched runs in full; the neutral run as one line per block of mu_t in parts per million (pair rounds)
awk -F, 'NR==1 || $4!=0' "$work/trace.csv" | gzip -n -9 > "$rec/data/trace-switched-seed1.csv.gz"
awk -F, 'NR>1 && $4==0 && $6!="B" {k=$1","$2; if (k!=p) {if (p!="") print line; line=$1"\t"$2"\t"; p=k; sep=""} line=line sep int($9*1e6+0.5); sep=" "} END{print line}' "$work/trace.csv" | gzip -n -9 > "$rec/data/neutral-mu-ppm-seed1.tsv.gz"
python3 -I "$here/summarise.py" "$journal/bwt_surface_and_output_cuts/strata/wikidata_strata.csv" "$rec/data" > "$rec/data/summary.txt"
cp "$rec/data/summary.csv" "$work/summary.csv"
python3 -I "$here/switch_anatomy.py" "$work" > "$rec/data/switch_anatomy.txt"
# Exploratory arm after freezing (README §11): mu* = 1.01 switches every pair round (unrestricted policy).
for w in "$win"/w??.bin; do b=$(basename "$w" .bin); mkdir -p "$work/full-$b"; echo "$b"; done |
  xargs -P4 -I{} sh -c "cd '$work/full-{}' && T20_SEEDS=3 T20_MUSTARS=1.01 ../windows --wikidata '$win/{}.bin' 2> log.txt"
{ head -n1 "$work/full-w00/summary.csv"; for d in "$work"/full-w??; do tail -n+2 "$d/summary.csv"; done; } > "$rec/data/exploratory-unrestricted-summary.csv"
