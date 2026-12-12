#!/usr/bin/env bash
set -euo pipefail
w=${1:?absolute scratch}
data=${2:?fixture root}
base=$(git rev-parse --show-toplevel)
rev=512c983fa5a2c20ee16e297272d7db05b3b4f81a
mkdir -p "$w"
git cat-file -e "$rev^{commit}" 2>/dev/null || git fetch -q --no-tags origin "$rev"
git -C "$base" archive "$rev" research/inverse-floor |tar -xC "$w"
inc="$base/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar"
flags=(-O3 -std=c++17 -Wall -Wextra -Werror -I"$inc" -I"$w/research/inverse-floor" -mbmi2 -mavx2 -mpopcnt)
for name in export trial ladder; do
    g++ "${flags[@]}" "$name.cpp" -o "$w/$name"
done
"$w/export" "$data/blocks" "$w/runs" "$w/raw"
"$w/ladder" |diff ladder.csv -
"$w/trial" "$w/runs" "$w/raw" >"$w/run.csv" 2>"$w/trial.log"
diff trial.log "$w/trial.log"
diff <(cut -d, -f1-21 run.csv) <(cut -d, -f1-21 "$w/run.csv")
python3 totals.py "$w/run.csv"
