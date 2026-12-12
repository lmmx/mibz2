#!/usr/bin/env bash
set -euo pipefail
w=${1:?scratch}
data=${2:?data}
arms=(tour_sk epoch_sk pair_sk pad_sk)
for t in pair pad
do
  "$w/${t}_check" "$data/wiki.bz2" verify "$w/check" 2>"$w/$t.log"
  cmp "$w/check" "$data/gold"
done
python3 report.py "$w" >audit.csv 2>totals.txt
bash ../replication/certify.sh "$w" "$data" "${arms[@]}" >cert.txt
python3 ../diagonal/robust.py "${arms[@]/#/$w/}" >altered.txt
python3 ../replication/parallel.py "$w" "$data" "${arms[@]}" >timings.csv
python3 report.py timings.csv >ratios.txt
