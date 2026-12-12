#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
w=${1:?fresh absolute scratch}
data=${2:?absolute fixture directory}
base=$(git rev-parse --show-toplevel)
d=$PWD
mkdir -p "$w"
tile=eac80ebf460f33c223ccedc4a14dc3ba3c388d77
git cat-file -e "$tile^{commit}" 2>/dev/null || git fetch -q --no-tags origin "$tile"
t=research/foundations/tile
git -C "$base" archive "$tile" "$t" |tar -xC "$w"
python3 score.py prices.csv|diff -u paired.txt -
bash ../reader/build.sh "$w/old" open open
bash ../reader/build.sh "$w/old" tour tour
bash build.sh "$w/letter" "$w/$t"
bash build.sh "$w/detail" "$w/$t" audit
cd "$w"
python3 "$d/run.py" "$w/letter" "$w/old" "$w/detail" "$data"
python3 "$d/score.py" prices.csv
for r in w3 d10;do cmp "tickets_$r.csv" "$d/tickets_$r.csv";done
