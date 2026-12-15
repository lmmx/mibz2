#!/bin/bash
# $1 checkout containing both commits, $2 new absolute scratch dir, $3 single trusted pin.
set -euo pipefail
repo=$1
z=$2
wiki=$3
pin=02c92e2fc376bd95ebad95ba0b3991c8f0306ade
price=58b3dd62af321b10d33039d67f5ce67a62084d43
echo "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915  $wiki" | sha256sum -c -
mkdir "$z"
mkdir -p "$z/target/floor" "$z/corpora"
git -C "$repo" archive "$pin" research/inverse-floor | tar xf - -C "$z"
git -C "$repo" archive "$price" research/composition-probes/rank-issue-lead research/composition-probes/direct-rank-load/pins.sha256 | tar xf - -C "$z"
cp "$wiki" "$z/corpora/wikidata.bz2"
cd "$z/research/inverse-floor"
flags=(-std=c++20 -Wall -Wextra -Werror -pedantic -mavx2 -mbmi2 -mpopcnt -O3)
echo "Preparing trusted phase"
bash phase.sh 2
echo "Reflecting"
bash reflect.sh 2
echo "Compiling room"
bash room.sh
sha256sum -c ../composition-probes/direct-rank-load/pins.sha256
g++ "${flags[@]}" shorten.cpp -o ../../target/tight
../../target/tight ../../target/floor/{room,phase,saving}.bin saving >"$z/saving.tsv" 2>"$z/saving.log"
grep saving.bin tight.hash | sha256sum -c -
g++ "${flags[@]}" reorder.cpp -o ../../target/reorder
../../target/reorder ../../corpora/wikidata.bz2 ../../target/floor/{saving,reorder}.bin >"$z/reorder.tsv" 2>"$z/reorder.log"
grep reorder.bin reorder.log | sha256sum -c -
