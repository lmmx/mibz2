#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
w=${1:?absolute scratch}
data=${2:?absolute fixtures}
if [ ! -f "$w/target/floor/reorder.bin" ]; then bash ../rotate/inputs.sh "$w" "$data";fi
source common.sh
for x in small point price bound;do
    g++ "${flags[@]}" "$x.cpp" -o "$v/$x"
done
for x in small point;do "$v/$x"|diff -u "$x.txt" -;done
for x in price bound;do "$v/$x" "$datafile"|cmp "$x.csv" -;done
python3 summary.py price.csv | diff -u results.txt -
python3 bound.py bound.csv | diff -u minima.txt -
python3 read.py readers.csv | diff -u read.txt -
g++ "${flags[@]}" -no-pie -fno-pie reader.cpp -o "$v/read"
taskset -c "${3:-0}" "$v/read" "$datafile" > "$v/fresh-readers.csv"
python3 read.py "$v/fresh-readers.csv"
