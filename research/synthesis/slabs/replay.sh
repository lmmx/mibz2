#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
w=${1:?absolute scratch}
data=${2:?absolute data}
v=${3:-$w/validation}
bash build.sh "$w" "$v" check price
for b in check_verify check;do
    "$w/$b" "$data/wiki.bz2" "$data/gold" >"$w/check.txt"
    cmp check.txt "$w/check.txt"
done
python3 price.py price.csv >"$w/prices.txt"
cmp prices.txt "$w/prices.txt"
