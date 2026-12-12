#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
w=${1:?scratch}
rustc -D warnings --edition 2021 -C opt-level=3 -C overflow-checks=yes -C debug-assertions=yes examples.rs -o "$w/examples"
"$w/examples"|cmp - examples.txt
for arm in open eager delay broad; do
 rustc -D warnings --edition 2021 -C opt-level=2 changed.rs --extern "mibz2=$w/lib$arm.rlib" -o "$w/change_$arm"
done
python3 altered.py "$w"/change_{open,eager,delay,broad} |tee altered.txt
