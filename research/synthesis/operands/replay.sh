#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
w=${1:?absolute scratch}
data=${2:?absolute fixture path}
if [ ! -f "$w/entropy" ];then bash ../first_hit/replay.sh "$w" "$data";fi
test "$(sha256sum "$w/entropy"|cut -d' ' -f1)" = 74b5a07b4c0d91cc37fca66c8c97b2d5f29019edee8c48ee1244291eeebaf5d3
flags=(-O3 -std=c++20 -march=skylake -I"$w/research/foundations/tile" -Wall -Wextra -Werror)
for name in census banks exact pareto install small;do
  g++ "${flags[@]}" "$name.cpp" -o "$w/$name"
  case "$name" in
    exact|install) "$w/$name" "$data/wiki.bz2" <"$w/entropy" |diff -u "$name.txt" -;;
    small) "$w/small"|diff -u small.txt -;;
    *) "$w/$name" "$data/wiki.bz2" <"$w/entropy"|cmp - "$name.csv";;
  esac
done
g++ "${flags[@]}" -O1 -g1 -no-pie -fsanitize=address,undefined -fno-sanitize-recover=all exact.cpp -o "$w/osan"
"$w/osan" "$data/wiki.bz2" <"$w/entropy" |diff -u exact.txt -
python3 census.py census.csv |diff -u totals.txt -
python3 banks.py banks.csv |diff -u split.txt -
python3 pareto.py pareto.csv |diff -u packed.txt -
