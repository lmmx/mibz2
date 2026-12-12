#!/usr/bin/env bash
set -euo pipefail
w=${1:?absolute scratch directory}
data=${2:?fixture directory}
cd "$(dirname "$0")"
mkdir -p "$w"
inc=$(git rev-parse --show-toplevel)/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
bash ../couples/export.sh "$w/geometry" "$data"
g++ -O3 -std=c++17 -Wall -Wextra -Werror -mbmi2 -mavx2 -mpopcnt -I"$inc" geometry.cpp -o "$w/geo"
"$w/geo" >"$w/tiny.txt"
cmp tiny.txt "$w/tiny.txt"
"$w/geo" "$data/blocks" "$w/geometry/g" >"$w/lines.csv"
cmp lines.csv "$w/lines.csv"
bash build.sh "$w" audit
python3 audit.py "$w" "$data" > "$w/audit.csv"
cmp audit.csv "$w/audit.csv"
python3 summarize.py "$w/lines.csv" "$w/audit.csv" > "$w/totals.txt"
cmp totals.txt "$w/totals.txt"
bash build.sh "$w" base
bash build.sh "$w" all
bash ../replication/certify.sh "$w" "$data" tour_sk raw_sk cursor_sk ordinal_sk chron_sk >"$w/cert.txt"
cmp cert.txt "$w/cert.txt"
python3 ../diagonal/robust.py "$w"/{tour_sk,raw_sk,cursor_sk,ordinal_sk,chron_sk} >"$w/altered.txt"
cmp altered.txt "$w/altered.txt"
python3 exercise.py "$w" "$w" >"$w/exercise.txt"
cmp exercise.txt "$w/exercise.txt"
python3 price.py time.csv
