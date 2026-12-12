#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
w=${1:?scratch}; d=${2:?fixtures};cpu=${3:-2}
mkdir -p "$w"
inc=../../../docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
flags=(-O3 -std=c++17 -Wall -Wextra -Werror -I"$inc" -mbmi2 -mavx2 -mpopcnt)
for p in test use;do
 g++ "${flags[@]}" "$p.cpp" -o "$w/records-$p"
 ref=records.csv;if test "$p" = use;then ref=use.csv;fi
 "$w/records-$p" "$d/blocks"|cmp - "$ref"
done
python3 summary.py price.csv|diff -u numbers.txt -
flags+=(-march=skylake -fno-pie -no-pie)
g++ "${flags[@]}" -O1 -fsanitize=address,undefined -fno-omit-frame-pointer price.cpp -o "$w/records-debug"
"$w/records-debug" "$d/blocks" 40 1 >/dev/null
g++ "${flags[@]}" price.cpp -o "$w/records-price"
taskset -c "$cpu" "$w/records-price" "$d/blocks" >"$w/price.csv"
python3 summary.py "$w/price.csv"
