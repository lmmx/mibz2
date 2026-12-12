#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
d=${1:?absolute fixture directory}
w=${2:?scratch directory}
mkdir -p "$w"
base=$(git rev-parse --show-toplevel)
inc=$base/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
for n in anonymous offer;do
    g++ -O3 -std=c++17 -mbmi2 -mavx2 -mpopcnt -Wall -Wextra -Werror -I"$inc" "$n.cpp" -o "$w/credit-$n"
done
"$w/credit-anonymous" "$d/blocks" >"$w/anon.txt"
cmp anon.txt "$w/anon.txt"
"$w/credit-offer" "$d/blocks" >"$w/case.csv"
cmp case.csv "$w/case.csv"
python3 tiny.py >"$w/tiny.txt"
cmp tiny.txt "$w/tiny.txt"
python3 envelope.py >"$w/envelope.txt"
cmp envelope.txt "$w/envelope.txt"
e=77a037e2f31c48a332219e878249d74db1e8d456
m=ee83361cbce0e20b1ba59765dadf08477d752137
git -C "$base" cat-file -e "$m^{commit}" 2>/dev/null || git -C "$base" fetch -q --no-tags origin "$m"
git -C "$base" cat-file -e "$e^{commit}" 2>/dev/null || git -C "$base" fetch -q --no-tags origin "$e"
git -C "$base" show "$e":release-envelope/run-20261212T172614Z.tar.gz >"$w/ref.tar.gz"
git -C "$base" show "$m":research/composition-probes/release-envelope/cuts.py >"$w/cuts.py"
python3 -B credit.py "$w" >"$w/traces.csv"
cmp traces.csv "$w/traces.csv"
python3 report.py
