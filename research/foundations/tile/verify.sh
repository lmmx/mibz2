#!/bin/bash
# Trusted full pin only, Linux x86-64 with BMI2, SSSE3 and AVX2.
set -eu
wiki=$1
entropy=$2
here=$PWD
d=$(mktemp -d)
trap 'rm -rf "$d"' EXIT
check_digest() {
  test "$(sha256sum "$1" | cut -d ' ' -f1)" = "$2"
}
check_digest "$wiki" 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915
check_digest "$entropy" 74b5a07b4c0d91cc37fca66c8c97b2d5f29019edee8c48ee1244291eeebaf5d3
for t in test_clock_tiles clock_tree quotient clock_obs
do
  echo "Checking $t"
  g++ -std=c++20 -Wall -O3 -march=skylake "$t.cpp" -o "$d/$t"
  case $t in
    clock_tree|test_clock_tiles)
      "$d/$t" "$wiki" <"$entropy" >"$d/$t.txt"
      cmp "$t.txt" "$d/$t.txt" ;;
    *) "$d/$t" "$wiki" <"$entropy" >"$d/$t.csv" ;;
  esac
done
(cd "$d" && sha256sum -c "$here/checks.sha256")
python3 summary.py "$d/clock_obs.csv"
python3 tile_stats.py tile1.txt tile2.txt
if [ "$#" -ge 3 ]
then
  bash tile_build.sh "$d/local" "$3"
  taskset -c "${4:-3}" "$d/local/driver" "$wiki" NAMNAMMANANMNMAAMNMNAMNAAMNNMAANMMANNAM >"$d/contrast.txt"
  cat "$d/contrast.txt"
  python3 tile_stats.py "$d/contrast.txt"
fi
