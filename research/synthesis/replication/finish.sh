#!/usr/bin/env bash
# Separate, follow-on experiment after the first timing. Same scratch archive.
set -euo pipefail
w=${1:?scratch}
data=${2:?fixture directory}
s=${3:?archive containing original seam arm via ../diagonal/grammar.sh}
bash build.sh "$w" seams
python3 audit.py "$w" "$data" seams_audit > edit.csv
bash certify.sh "$w" "$data" edit edit_sk > edit-cert.txt
rustc --edition=2021 -C opt-level=3 -C codegen-units=1 "$PWD/../diagonal/bench.rs" --extern "mibz2=$s/libmibz2.rlib" -o "$w/seams"
python3 ../diagonal/robust.py "$w"/{open,tour,seams,edit,edit_sk} > edit-altered.txt
python3 parallel.py "$w" "$data" open seams tour edit > combinations.csv
python3 parallel.py combinations.csv > combinations.txt
