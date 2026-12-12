#!/bin/bash
# Local, valid pinned input. Run at the repository root. Several GB under target.
set -euo pipefail
p="$PWD/research/composition-probes/direct-rank-load"
pin=449b0deefee087446da0b9862e7392ef824b67b1
mkdir -p target
y=$(mktemp -d "$PWD/target/rank-rotation.XXXXXX")
echo "Results under $y"
mkdir -p "$y"/{target/floor,corpora}
f="$y/research/inverse-floor"
git archive "$pin" research/inverse-floor | tar xf - -C "$y"
echo '82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915  corpora/wikidata.bz2' | sha256sum -c -
cp corpora/wikidata.bz2 "$y/corpora/"
(
    cd "$f"
    bash phase.sh 2
    bash reflect.sh 2
    bash room.sh
    sha256sum -c "$p/pins.sha256"
)
python3 -B "$p/producer.py" "$f" > "$y/producer.hpp"
flags=(-std=c++20 -O3 -Wall -Wextra -Werror -pedantic -mavx2 -mbmi2 -mpopcnt -fno-pie -no-pie -I"$f")
sed '/^#ifndef BUILD_FROM_RANKS$/d; $d; s/occupancy total_lines/occupancy active_lines/' "$p/rotate.cpp" > "$y/rotate.cpp"
echo "2aeba992d47993e72bee0cb97656e9f9428de4bf10a00fbcf6a30bc6bd29f7ab  $y/rotate.cpp" | sha256sum -c -
g++ "${flags[@]}" "$y/rotate.cpp" -o "$y/rotate"
g++ "${flags[@]}" -I"$y" "$p/direct.cpp" -o "$y/direct"
taskset -c "${1:-2}" "$y/rotate" "$y/target/floor/"{room,phase}.bin > "$y/first.tsv" 2> "$y/first.log"
sed '1s/active_lines/total_lines/' "$y/first.log" | cmp "$p/census.txt" -
python3 -B "$p/report.py" "$y/first.tsv" > "$y/rotation.txt"
taskset -c "${1:-2}" "$y/direct" "$y/corpora/wikidata.bz2" "$y/target/floor/" > "$y/direct.tsv" 2> "$y/direct.log"
tail -n+2 "$y/direct.log" | cmp "$p/census.txt" -
python3 -B "$p/report.py" "$y/direct.tsv" direct > "$y/direct.txt"
grep 'clears' "$y/"{rotation,direct}.txt
