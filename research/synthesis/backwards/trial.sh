#!/usr/bin/env bash
set -euo pipefail
w=${1:?scratch}
data=${2:?fixture path}
arms=(tour_sk back_sk short_sk fused_sk)
"$w/fused_audit_sk" "$data/wiki.bz2" verify "$w/check" 2>"$w/fused.log"
cmp "$w/check" "$data/gold"
python3 review.py "$w" >fused.txt
grep '^reverse' "$w/fused.log" >"$w/reverse.log"
python3 admit.py "$w/reverse.log" >"$w/reverse.csv"
cut -d, -f1-4,7 "$w/reverse.csv" | diff - <(cut -d, -f1-4,7 admitted.csv)
bash ../replication/certify.sh "$w" "$data" "${arms[@]}" >cert.txt
python3 ../diagonal/robust.py "${arms[@]/#/$w/}" >altered.txt
python3 ../replication/parallel.py "$w" "$data" "${arms[@]}" >timings.csv
python3 review.py timings.csv >ratios.txt
