#!/usr/bin/env bash
set -euo pipefail
w=${1:?fresh scratch}
data=${2:?fixture root}
base=$(git rev-parse --show-toplevel)
rev=512c983fa5a2c20ee16e297272d7db05b3b4f81a
mkdir -p "$w"
git cat-file -e "$rev^{commit}" 2>/dev/null || git fetch -q --no-tags origin "$rev"
git -C "$base" archive "$rev" research/inverse-floor |tar -xC "$w"
python3 ../owners/prepare.py "$w"
inc="$base/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar"
g++ -O3 -std=c++17 -Wall -Wextra -Werror -I"$inc" -I"$w" -I"$w/research/inverse-floor" -mbmi2 -mavx2 -mpopcnt pack.cpp -o "$w/pack"
"$w/pack" "$data/blocks" "$w" >"$w/programs.csv"
diff <(cut -d, -f1-10 programs.csv) <(cut -d, -f1-10 "$w/programs.csv")
(cd "$w"; sha256sum raw.bin order8.bin) |diff hashes.txt -
