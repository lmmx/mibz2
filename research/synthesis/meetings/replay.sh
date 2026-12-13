#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
w=${1:?absolute new scratch directory}
d=${2:?absolute fixture root}
mkdir -p "$w"
rev=97e537db228dbafdcd10e7d9c0d8f90bfc418cb2
git cat-file -e "$rev^{commit}" 2>/dev/null || git fetch -q --no-tags origin "$rev"
git -C "$(git rev-parse --show-toplevel)" archive "$rev" research/inverse-floor |tar -xf - -C "$w"
flags=(-O3 -std=c++20 -Wall -Wextra -Werror -pedantic -mpclmul -mavx2 -mbmi2 -I"$w/research/inverse-floor")
for code in trial cases;do
    out=cases.csv
    if [[ "$code" == trial ]];then out=meet.csv;fi
    g++ "${flags[@]}" "$code.cpp" -o "$w/$code"
    "$w/$code" "$d/wiki.bz2" > "$w/$out"
    cmp "$w/$out" "$out"
done
python3 score.py time.csv |diff -u results.txt -
python3 score.py again.csv |diff -u extra.txt -
if [[ "${3:-}" == price ]];then
    for n in 12 30;do
        bash time.sh "$w" "$d" "$n" "${4:-0 1 2 3}" >"$w/time$n.csv" 2>"$w/time$n.log"
        python3 score.py "$w/time$n.csv"
    done
fi
