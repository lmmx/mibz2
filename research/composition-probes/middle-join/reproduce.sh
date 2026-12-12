#!/usr/bin/env bash
# From the repository root. Four pinned commits must be available.
set -euo pipefail
p=$(cd "$(dirname "$0")" && pwd)
d=${1:?absolute new scratch directory}
test ! -e "$d/events"
mkdir -p "$d"
windows=a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a
library=069ced90252dba71c38bcd62ec079c1503f07c39
j=docs/journal/2026-12-05-algebra-of-computational-structures/assembly-checks/assembly_open_prepare.py
git archive "$windows" windows/wikidata-20261019 | tar -xf - -C "$d"
git archive c5e9e2e3369ae4d116e08b8739b0b8248360bd92 "$j" | tar -xf - -C "$d"
git archive "$library" src | tar -xf - -C "$d"
python3 "$d/$j" "$d/windows/wikidata-20261019" "$d/blocks" > "$d/fixtures"
grep -F '431 CRC-checked blocks, corpus 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915' "$d/fixtures"
rustc --edition=2021 --crate-type=rlib --crate-name mibz2 -O "$d/src/lib.rs" -o "$d/libmibz2.rlib"
a="$d/arrival"
h="$a/research/synthesis/arrival_bank"
inc=docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
mkdir -p "$a"
git archive c400291cd9d68bccef6c2e481be2694bfeccc3ea research/synthesis/{arrival_bank,pull,feedback,chains,diagonal} "$inc" | tar -xf - -C "$a"
sed -i -e '/location\[x+j\]=value+j;/a\            advance(location,x+j,value+j);' \
    -e '/pool.insert(pool.end(),text.begin(),text.end());/a\        record(x,w,value,span[value>>16]);' "$h/resident.hpp"
g++ -O3 -std=c++17 -Wall -Wextra -Werror -mbmi2 -mavx2 -mpopcnt -I"$a/$inc" -I"$h" \
    "$p/live.cpp" -o "$d/live"
"$d/live" "$d/blocks" "$d/events" > "$d/program.csv"
cmp "$h/actual.csv" "$d/program.csv"
sha256sum "$d/events"
echo "f8faf64aacc22f04a366841137b5ff979215ce09214e38c1307f3618da521c12  $d/events" | sha256sum -c -
python3 "$p/report.py" "$p/results" | diff -u "$p/results/summary.txt" -
rustc --edition=2021 -C opt-level=3 -C target-cpu=native -D warnings --extern "mibz2=$d/libmibz2.rlib" "$p/price.rs" -o "$d/price"
if [[ ${2:-archive} == measure ]]; then
    bzip2 -dc corpora/wikidata.bz2 > "$d/raw"
    echo "3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf  $d/raw" | sha256sum -c -
    for core in 1 3; do
        taskset -c "$core" "$d/price" "$d/events" "$d/raw" > "$d/prices-$core"
        test "$(wc -l < "$d/prices-$core")" = 13793
    done
    python3 "$p/report.py" "$d"
fi
