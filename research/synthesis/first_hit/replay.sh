#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
w=${1:?fresh absolute directory}
data=${2:?absolute fixture directory}
mkdir -p "$w"
tile=eac80ebf460f33c223ccedc4a14dc3ba3c388d77
ref=b292a2add4cf6718ae054369fb510fead4fc6c84
f=research/foundations
for x in "$tile" "$ref";do
  git cat-file -e "$x^{commit}" 2>/dev/null || git fetch -q --no-tags origin "$x"
done
git -C ../../.. archive "$tile" "$f/tile" "$f/connection-halving"|tar -xC "$w"
git -C ../../.. archive "$ref" src|tar -xC "$w"
t="$w/$f/tile"
wiki="$data/wiki.bz2"
test "$(sha256sum "$wiki"|cut -d' ' -f1)" = 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915
rustc --edition=2021 --crate-type rlib --crate-name mibz2 "$w/src/lib.rs" -O -o "$w/libmibz2.rlib"
rustc --edition=2021 "$w/$f/connection-halving/entropy.rs" --extern mibz2="$w/libmibz2.rlib" -O -o "$w/observe"
"$w/observe" "$wiki">"$w/entropy"
test "$(sha256sum "$w/entropy"|cut -d' ' -f1)" = 74b5a07b4c0d91cc37fca66c8c97b2d5f29019edee8c48ee1244291eeebaf5d3
flags=(-O3 -std=c++20 -march=skylake -I"$t" -Wall -Wextra -Werror)
g++ "${flags[@]}" check.cpp -o "$w/check"
"$w/check" "$wiki" <"$w/entropy" |diff -u check.txt -
g++ "${flags[@]}" -O1 -g1 -fsanitize=address,undefined -fno-sanitize-recover=all -no-pie check.cpp -o "$w/san"
"$w/san" "$wiki" <"$w/entropy" |diff -u check.txt -
python3 price.py NMDHB price.txt|diff -u score.txt -
if [ "$#" -gt 2 ]; then
    bash build.sh "$t" "$w/build" "$w"
    taskset -c "$3" "$w/build/driver" "$wiki" DHB "$(python3 price.py NMDHB)" >"$w/price.txt"
    python3 price.py NMDHB "$w/price.txt"
fi
