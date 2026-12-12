#!/usr/bin/env bash
set -euo pipefail
w=${1:?scratch}
data=${2:?data}
arms=(tour_sk epoch_sk pair_sk line_sk)
bash ../replication/certify.sh "$w" "$data" "${arms[@]}" >extra-cert.txt
python3 ../diagonal/robust.py "${arms[@]/#/$w/}" >extra-altered.txt
python3 ../replication/parallel.py "$w" "$data" "${arms[@]}" >recheck.csv
sed s/pad_sk/line_sk/g report.py >"$w"/repeat.py; python3 "$w"/repeat.py recheck.csv >extra-ratios.txt
