#!/usr/bin/env bash
set -euo pipefail
w=${1:?absolute scratch}
data=${2:?fixture root}
base=$(git rev-parse --show-toplevel)
rev=512c983fa5a2c20ee16e297272d7db05b3b4f81a
mkdir -p "$w"
git cat-file -e "$rev^{commit}" 2>/dev/null || git fetch -q --no-tags origin "$rev"
git -C "$base" archive "$rev" research/inverse-floor |tar -xC "$w"
python3 prepare.py "$w"
inc="$base/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar"
flags=(-O3 -std=c++17 -Wall -Wextra -Werror -I"$inc" -I"$w" -I"$w/research/inverse-floor" -mbmi2 -mavx2 -mpopcnt)
g++ "${flags[@]}" -g trial.cpp -o "$w/own"
"$w/own" 2>&1 |diff tiny.log -
"$w/own" "$data/blocks" >"$w/measurements.csv" 2>"$w/pinned.log"
diff pinned.log "$w/pinned.log"
diff <(cut -d, -f1-35 measurements.csv) <(cut -d, -f1-35 "$w/measurements.csv")
python3 totals.py "$w/measurements.csv"
