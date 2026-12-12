#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
w=${1:?absolute scratch};data=${2:?absolute data}
for mode in base all audit;do bash build.sh "$w" "$mode";done
python3 audit.py "$w" "$data" >"$w/audit.csv"
# Retained vector capacities depend on thread assignment.
diff -u <(cut -d, -f1-6 audit.csv) <(cut -d, -f1-6 "$w/audit.csv")
python3 count.py "$w/audit.csv"
bash ../replication/certify.sh "$w" "$data" open_sk tour_sk idle_sk tape_sk late_sk |diff -u cert.txt -
python3 ../diagonal/robust.py "$w"/{open_sk,tour_sk,idle_sk,tape_sk,late_sk} |diff -u altered.txt -
python3 exercise.py "$w" "$w"|diff -u exercise.txt -
python3 price.py "$w" "$data" > "$w/time.csv"
python3 price.py "$w/time.csv"
