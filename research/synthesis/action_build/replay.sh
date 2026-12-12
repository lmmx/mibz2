#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
w=${1:?absolute scratch}
data=${2:?absolute fixtures}
if [ ! -f "$w/build/libmasks.rlib" ];then
    RUSTUP_TOOLCHAIN=1.90.0 bash ../first_hit/replay.sh "$w" "$data" "${3:-3}"
fi
t="$w/research/foundations/tile"
flags=(-std=c++20 -O3 -march=skylake -I"$t" -Wall -Wextra -Werror)
g++ "${flags[@]}" check.cpp -o "$w/accheck"
"$w/accheck" "$data/wiki.bz2" <"$w/entropy"|cmp - checks.csv
python3 checks.py checks.csv ../operands/pareto.csv |diff -u totals.txt -
g++ "${flags[@]}" -O1 -g1 -fsanitize=address,undefined -fno-sanitize-recover=all -no-pie wire.cpp -o "$w/wireSan"
"$w/wireSan" "$data/wiki.bz2" <"$w/entropy"|diff -u wire.txt -
python3 price.py NMPS price.txt|diff -u result.txt -
python3 ../letter_queue/score.py paid/prices.csv|diff -u paid/paired.txt -
if [ $# -gt 2 ];then
    RUSTUP_TOOLCHAIN=1.90.0 bash build.sh "$w"
    taskset -c "$3" "$w/action" "$data/wiki.bz2" PS "$(python3 price.py NMPS)" >"$w/action.txt"
    python3 price.py NMPS "$w/action.txt"
fi
if [ $# -gt 3 ];then
    export RUSTUP_TOOLCHAIN=1.99.1
    bash ../reader/build.sh "$w/original" open open
    bash ../reader/build.sh "$w/original" tour tour
    bash ticket.sh "$w/post" "$t"
    bash ticket.sh "$w/audit" "$t" audit
    bash paid.sh "$w/post" "$w/original" "$w/audit" "$data" "$w/new"
    for i in w3 d10;do cmp paid/tickets_$i.csv "$w/new/tickets_$i.csv";done
fi
