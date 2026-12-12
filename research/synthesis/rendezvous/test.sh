#!/usr/bin/env bash
set -euo pipefail
w=${1:?scratch}
data=${2:?data}
arms=(tour_sk fused_sk large_sk small_sk)
"$w/page_check" "$data/wiki.bz2" verify "$w/check" 2>"$w/check.log"
cmp "$w/check" "$data/gold"
"$w/short_check" "$data/wiki.bz2" verify "$w/check" 2>"$w/checks.log"
cmp "$w/check" "$data/gold"
python3 report.py "$w" >linked.csv 2>tallies.txt
bash ../replication/certify.sh "$w" "$data" "${arms[@]}" >cert.txt
python3 ../diagonal/robust.py "${arms[@]/#/$w/}" >altered.txt
python3 ../replication/parallel.py "$w" "$data" "${arms[@]}" >timings.csv
python3 report.py timings.csv >ratios.txt
