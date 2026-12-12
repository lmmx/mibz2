#!/usr/bin/env bash
set -euo pipefail
w=${1:?absolute scratch path}
d=${2:?fixture directory with blocks, wiki.bz2 and gold}
cd "$(dirname "$0")"
for v in audit control trial; do
    bash build.sh "$w" "$v"
done
for v in audit exercise cert altered; do
    case "$v" in
    audit) bash audit.sh "$w" "$d" >"$w/audit.csv";cmp audit.csv "$w/audit.csv";;
    exercise) python3 exercise.py "$w" >"$w/exercise.txt";cmp exercise.txt "$w/exercise.txt";;
    cert) bash ../replication/certify.sh "$w" "$d" open_sk tour_sk fold_sk wide_sk slim_sk >"$w/cert.txt";cmp cert.txt "$w/cert.txt";;
    altered) python3 ../diagonal/robust.py "$w"/{open_sk,tour_sk,fold_sk,wide_sk,slim_sk} >"$w/altered.txt";cmp altered.txt "$w/altered.txt";;
    esac
done
python3 price.py time.csv
