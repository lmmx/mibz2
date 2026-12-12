#!/usr/bin/env bash
set -euo pipefail
w=${1:?scratch}
data=${2:?fixture}
control=${3:?replication archive}
for arm in open tour; do cp "$control/$arm" "$w/$arm"; done
bash ../replication/certify.sh "$w" "$data" borrow short > cert.txt
python3 ../diagonal/robust.py "$w"/{open,tour,borrow,short} > altered.txt
python3 ../replication/parallel.py "$w" "$data" open tour borrow short > parallel.csv
python3 ../replication/parallel.py parallel.csv > parallel.txt
