#!/usr/bin/env bash
set -euo pipefail
D=$(dirname "$0")
arm=$1; raw=$2
test ! -e "$raw/$arm.csv.gz"
python3 "$D/stage.py" "$W" "$arm" probe -Ctarget-cpu=x86-64-v3
echo m,bytes,bits,pages,quanta,groups,literal,runs,round,stock,safe,pack,full,free > "$W/$arm.csv"
taskset -c 2 "$W/$arm-probe" "$W/train.bz2" "$W/train.ref" 1 > "$W/$arm-check.csv" 2>>"$W/$arm.csv" || { tail -10 "$W/$arm.csv"; exit 1; }
gzip -nc "$W/$arm.csv" > "$raw/$arm.csv.gz"
python3 "$D/packet_price.py" "$raw/$arm.csv.gz" |tee "$raw/$arm.txt"
