#!/usr/bin/env bash
set -euo pipefail
base=$(git rev-parse --show-toplevel)
w=${1:?absolute scratch}
data=${2:?absolute fixture path}
pin=02c92e2fc376bd95ebad95ba0b3991c8f0306ade
drev=58b3dd62af321b10d33039d67f5ce67a62084d43
mkdir -p "$w"/{target/floor,corpora}
for id in "$pin" "$drev";do git cat-file -e "$id^{commit}" 2>/dev/null || git fetch -q --no-tags origin "$id";done
git -C "$base" archive "$pin" research/inverse-floor|tar xf - -C "$w"
git -C "$base" archive "$drev" research/composition-probes/rank-issue-lead research/composition-probes/direct-rank-load|tar xf - -C "$w"
cp "$data/wiki.bz2" "$w/corpora/wikidata.bz2"
cd "$w"
echo '82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915  corpora/wikidata.bz2' |sha256sum -c -
cd research/inverse-floor
bash phase.sh 2
bash reflect.sh 2
bash room.sh
sha256sum -c ../composition-probes/direct-rank-load/pins.sha256
flags=(-std=c++20 -Wall -Wextra -Werror -pedantic -mavx2 -mbmi2 -mpopcnt -O3)
g++ "${flags[@]}" shorten.cpp -o ../../target/tight
../../target/tight ../../target/floor/{room,phase,saving}.bin saving > ../../saving.tsv 2> ../../saving.log
grep saving.bin tight.hash | sha256sum -c -
g++ "${flags[@]}" reorder.cpp -o ../../target/reorder
../../target/reorder ../../corpora/wikidata.bz2 ../../target/floor/{saving,reorder}.bin > ../../reorder.tsv 2> ../../reorder.log
grep reorder.bin reorder.log | sha256sum -c -
